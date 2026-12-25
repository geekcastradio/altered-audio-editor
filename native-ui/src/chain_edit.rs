// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What the Voice Chain panel does to a chain, by the app's own rules (`voice_chain.rs`): effects
//! put in, moved and replaced in their numbered slots, presets, and files of presets.

use std::collections::HashSet;
use std::path::Path;

use serde_json::{json, Value};

use crate::chain_panel::{places, Want, SLOTS};
use crate::context::Item;
use crate::effect_presets::sanitize_bank;
use crate::multitrack::{Levels, Slot, SlotId};
use crate::preset_menu::{info_from_json, preset_menu, MenuRow, PresetRef, RowAction};
use crate::preset_pack::{bank_json, merge_pack, pack_presets, read_pack};
use crate::shell::View;
use crate::voice_chain as rules;

const FULL: &str = "A Voice Chain holds 16 effects.";

/// The chain as the app's rules read it.
fn to_json(slots: &[Slot], l: Levels) -> Value {
    let one = |s: &Slot| {
        json!({
            "id": s.id.0.to_string(), "effect": s.effect, "enabled": s.enabled,
            "params": s.params, "preset": s.preset, "position": s.at,
        })
    };
    json!({
        "enabled": l.on, "input_gain_db": l.input_db, "output_gain_db": l.output_db,
        "mix": l.mix, "slots": slots.iter().map(one).collect::<Vec<_>>(),
    })
}

/// The chain the rules gave back. An effect that was there before keeps what the rules do not know
/// of: a plug-in's own settings and what an effect has loaded.
fn from_json(v: &Value, was: &[Slot]) -> (Vec<Slot>, Levels) {
    let one = |s: &Value| {
        let id = s["id"].as_str().and_then(|i| uuid::Uuid::parse_str(i).ok());
        let old = was.iter().find(|w| Some(w.id.0) == id);
        let mut out = old.cloned().unwrap_or_default();
        out.id = id.map_or_else(Default::default, SlotId);
        out.effect = s["effect"].as_str().unwrap_or("").to_string();
        out.enabled = s["enabled"] != false;
        out.params = serde_json::from_value(s["params"].clone()).unwrap_or_default();
        out.preset = s["preset"].as_str().map(str::to_string);
        out.at = s["position"].as_f64().map(|p| p as u32);
        out
    };
    let slots = v["slots"]
        .as_array()
        .into_iter()
        .flatten()
        .map(one)
        .collect();
    let num = |key: &str, or: f64| v[key].as_f64().unwrap_or(or) as f32;
    let levels = Levels {
        input_db: num("input_gain_db", 0.0),
        output_db: num("output_gain_db", 0.0),
        mix: num("mix", 1.0),
        on: v["enabled"] != false,
    };
    (slots, levels)
}

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn refs(all: &[Value]) -> Vec<PresetRef> {
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    let one = |p: &Value| PresetRef {
        name: text(&p["name"]),
        group: text(&p["group"]),
    };
    all.iter().map(one).collect()
}

fn rows_of(all: Vec<MenuRow>) -> Vec<Item> {
    let one = |row: MenuRow| match row {
        MenuRow::Sep => Item::sep(),
        MenuRow::Sub { label, items } => Item::sub(&label, rows_of(items)),
        MenuRow::Item {
            label,
            hint,
            action,
        } => {
            let act = match action {
                RowAction::Pick(name) => format!("vc:pick:{name}"),
                RowAction::ExportPresets => "vc:save-pack:".into(),
                RowAction::ImportPresets => "vc:load-pack:".into(),
                RowAction::ImportChainsFromXml => "vc:racks:".into(),
            };
            Item {
                shortcut: hint.unwrap_or_default(),
                ..Item::new(&label, &act)
            }
        }
    };
    all.into_iter().map(one).collect()
}

fn count(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

impl View {
    fn own_chain_presets(&self) -> Vec<Value> {
        rules::sanitize_presets(&self.saved_value(crate::presets::USER_KEY))
    }

    /// Changes the chain the panel shows by one of the rules. False when it is full.
    fn chain_by(&mut self, make: impl FnOnce(&Value) -> Option<Value>) -> bool {
        let Some(track) = self.chain_target() else {
            return false;
        };
        let Some((slots, levels, _)) = self.chain_of(track) else {
            return false;
        };
        let Some(next) = make(&to_json(&slots, levels)) else {
            self.chosen = Some(FULL.into());
            return false;
        };
        let (slots, levels) = from_json(&next, &slots);
        self.set_chain_and(track, slots, levels);
        true
    }

    /// Moves effect `n` to numbered slot `to`; an effect already there moves down one.
    pub(crate) fn move_effect(&mut self, track: usize, n: usize, to: usize) {
        let chain = self.chain_of(track).map(|c| c.0).unwrap_or_default();
        let Some(id) = chain.get(n).map(|s| s.id.0) else {
            return;
        };
        let text = id.to_string();
        if self.chain_by(|c| Some(rules::move_slot_to_index(c, &text, to as f64))) {
            let now = self.chain_of(track).map(|c| c.0).unwrap_or_default();
            self.chain_slot = now.iter().position(|s| s.id.0 == id);
        }
    }

    /// Puts an effect in the chain: in numbered slot `at`, or after the last one. Its row in the
    /// chain, or None when there is no room.
    pub(crate) fn put_effect(&mut self, slot: Slot, at: Option<usize>) -> Option<usize> {
        let track = self.chain_target()?;
        let id = slot.id.0;
        let new = to_json(&[slot], Levels::default())["slots"][0].clone();
        let done = self.chain_by(|c| match at {
            Some(at) => rules::add_slot_at(c, &new, at as f64),
            None => rules::add_slot(c, &new, None),
        });
        if !done {
            return None;
        }
        let now = self.chain_of(track)?.0;
        let n = now.iter().position(|s| s.id.0 == id);
        self.chain_slot = n;
        n
    }

    /// The held effect let go over the effects in a header: that track gets a copy. True when it
    /// was over one.
    pub(crate) fn chain_onto_header(
        &mut self,
        w: f32,
        h: f32,
        at: egui::Pos2,
        slot: &Slot,
    ) -> bool {
        let Some((to, row)) = self.header_slot_at(w, h, at) else {
            return false;
        };
        let mut slot = slot.clone();
        (slot.id, slot.at) = (Default::default(), None);
        let mut chain = self.header_chain(to);
        if chain.len() >= SLOTS {
            self.chosen = Some(FULL.into());
            return true;
        }
        chain.insert(row.min(chain.len()), slot);
        self.set_header_chain(to, chain);
        true
    }

    /// Picks a preset by name. A whole chain takes the place of the one there; one effect is added
    /// to it.
    pub(crate) fn pick_preset(&mut self, name: &str) {
        let own = self.own_chain_presets();
        let all = own.into_iter().chain(rules::builtin_presets());
        let found = all.into_iter().find(|p| p["name"] == name);
        let (Some(track), Some(p)) = (self.chain_target(), found) else {
            return;
        };
        let known = crate::dsp::effects::full_catalog();
        let known: HashSet<String> = known.into_iter().map(|e| e.id.to_string()).collect();
        self.vc.last = Some(name.to_string());
        if !self.chain_by(|c| rules::apply_preset(c, &p, &known, &mut new_id)) {
            return;
        }
        let n = self.chain_of(track).map_or(0, |c| c.0.len());
        if rules::adds_one(&p) {
            self.chain_slot = n.checked_sub(1);
        } else {
            self.chain_slot = (n > 0).then_some(0);
            if !self.clip_scope || track >= crate::multitrack::BUS {
                self.preset_of.insert(track, name.to_string());
            }
        }
    }

    pub(crate) fn chain_preset_rows(&self) -> Vec<Item> {
        let own = refs(&self.own_chain_presets());
        let builtin = refs(&rules::builtin_presets());
        let info = info_from_json(&rules::preset_data()["info"]);
        let rows = preset_menu(&own, &builtin, &info, &self.vc.stars, true, true);
        rows_of(rows)
    }

    /// A row of the panel's own menus.
    pub(crate) fn chain_menu_act(&mut self, act: &str) {
        let (what, rest) = act.split_once(':').unwrap_or((act, ""));
        match what {
            "pick" => self.pick_preset(rest),
            "gone" => self.delete_user_preset(rest),
            "save-pack" => {
                if self.pack_size() == 0 {
                    self.chosen = Some("You have no saved presets to export yet.".into());
                } else {
                    self.vc.want = Some(Want::Save);
                }
            }
            "load-pack" => self.vc.want = Some(Want::Load),
            _ => self.vc.want = Some(Want::Racks),
        }
    }

    fn pack_size(&self) -> usize {
        let bank = sanitize_bank(&self.saved_value(crate::fx_window::BANK));
        self.own_chain_presets().len() + bank.iter().map(|b| b.1.len()).sum::<usize>()
    }

    /// The file for presets was picked.
    pub fn chain_file(&mut self, want: Want, path: &Path) {
        let bad = |e: std::io::Error| format!("{}: {e}", path.display());
        let done = match want {
            Want::Save => {
                let bank = sanitize_bank(&self.saved_value(crate::fx_window::BANK));
                let text = pack_presets(&self.own_chain_presets(), &bank);
                let n = self.pack_size();
                let said = |()| format!("Exported {}.", count(n, "preset"));
                std::fs::write(path, text).map(said).map_err(bad)
            }
            Want::Load => std::fs::read_to_string(path)
                .map_err(bad)
                .and_then(|t| self.add_pack(&t)),
            Want::Racks => std::fs::read(path)
                .map_err(bad)
                .map(|t| self.add_racks(&String::from_utf8_lossy(&t))),
        };
        match done {
            Ok(said) => self.chosen = Some(said),
            Err(e) => self.went_wrong(&e),
        }
        self.load_user_presets();
    }

    /// Adds the presets of a pack. Nothing there is replaced; a name that is taken gets a number.
    fn add_pack(&mut self, text: &str) -> Result<String, String> {
        let pack = match read_pack(text) {
            Ok(p) => p,
            Err(why) => return Ok(why),
        };
        let bank = sanitize_bank(&self.saved_value(crate::fx_window::BANK));
        let taken: Vec<String> = refs(&rules::builtin_presets())
            .into_iter()
            .map(|p| p.name)
            .collect();
        let m = merge_pack(&self.own_chain_presets(), &bank, &pack, &taken);
        self.save_value(crate::presets::USER_KEY, json!(m.chains));
        self.save_value(crate::fx_window::BANK, bank_json(&m.bank));
        let n = m.added_chains + m.added_effects;
        if n == 0 {
            return Ok("Everything in that pack is already here.".into());
        }
        let mut said = format!("Added {}", count(n, "preset"));
        if m.renamed > 0 {
            let more = m.renamed;
            said.push_str(&format!("; {more} got a new name because theirs was taken"));
        }
        if m.full > 0 {
            said.push_str(&format!("; {} did not fit (60 per effect)", m.full));
        }
        Ok(format!("{said}."))
    }

    /// Adds the effect chains of another editor's preset file.
    fn add_racks(&mut self, xml: &str) -> String {
        let r = crate::rack_import::import_racks(xml);
        if r.chains == 0 {
            return "No effect chains were found in that file. Pick the effect presets .xml file you exported from your other editor.".into();
        }
        let made = crate::rack_import::import_to_value(&r);
        let new = rules::sanitize_presets(&made["presets"]);
        let mut all = self.own_chain_presets();
        all.retain(|p| !new.iter().any(|n| n["name"] == p["name"]));
        all.extend(new);
        let name = |p: &Value| p["name"].as_str().unwrap_or("").to_lowercase();
        all.sort_by_key(name);
        self.save_value(crate::presets::USER_KEY, json!(all));
        let mut said = format!(
            "Imported {} under Yours. They use the same effects in the same order with our starting settings; limiter ceilings carry over.",
            count(r.chains, "chain")
        );
        if !r.missing.is_empty() {
            let n = r.missing.len();
            let some: Vec<&str> = r.missing.iter().take(4).map(|m| m.0.as_str()).collect();
            said.push_str(&format!(
                " {} no match here and left out: {}{}.",
                match n {
                    1 => "1 effect has".to_string(),
                    n => format!("{n} effects have"),
                },
                some.join(", "),
                if n > 4 { ", and more" } else { "" }
            ));
        }
        said
    }

    /// The numbered slot effect `n` shows in.
    pub fn slot_place(&self, n: usize) -> Option<usize> {
        let chain = self.chain_of(self.chain_target()?)?.0;
        places(&chain).get(n).copied()
    }
}
