// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What the screen says in Spanish: every menu, panel, dialog and right-click menu is painted in
//! English and in Spanish, and what reads the same in both has to be on the list of words that
//! are meant to (`data/same-in-spanish.txt`). `SHOT=folder,part of a name` keeps pictures.
#![cfg(feature = "media")]

use aae_native_ui::context::Item;
use aae_native_ui::lang;
use aae_native_ui::menus::Kind;
use aae_native_ui::shell::{draw_view, Scene, View};
use aae_native_ui::waveedit::wave_data;
use egui::{pos2, Shape};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn words_of(s: &Shape, out: &mut BTreeSet<String>) {
    match s {
        Shape::Text(t) => {
            out.insert(t.galley.text().trim().to_string());
        }
        Shape::Vec(all) => all.iter().for_each(|s| words_of(s, out)),
        _ => {}
    }
}

fn painted(ctx: &egui::Context, v: &View) -> BTreeSet<String> {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(W, H),
        )),
        ..Default::default()
    };
    let out = ctx.run_ui(input, |ui| draw_view(ui.ctx(), W, H, v));
    let mut words = BTreeSet::new();
    out.shapes
        .iter()
        .for_each(|s| words_of(&s.shape, &mut words));
    words
}

/// Something a person reads: a word of three letters or more, not all capitals.
fn reads(s: &str) -> bool {
    s.split(|c: char| !c.is_ascii_alphabetic())
        .any(|w| w.len() > 2 && w[1..].bytes().all(|b| b.is_ascii_lowercase()))
        && !s.starts_with('/')
        && !s.starts_with("Ctrl+")
        && !s.starts_with("Shift+")
        && !s.starts_with("Core ")
}

fn start(state: &str) -> View {
    let wave = state == "wave";
    let mut v = View::demo(if wave {
        Scene::Waveform
    } else {
        Scene::Multitrack
    });
    v.size = (W, H);
    let pcm = Arc::new(vec![0.1f32; 48_000 * 12 * 2]);
    match state {
        "empty" => {
            v.session_source = None;
            v.begin_blank();
        }
        "wave" => {
            v.wave = Arc::new(wave_data("synthetic", &pcm, 48_000, 2));
            let wave = v.wave.clone();
            v.open_audio(&wave, pcm, 48_000);
            v.tracks.clear();
        }
        _ => {
            v.media = vec![Some(v.wave.clone())];
            for c in v.tracks.iter_mut().flat_map(|t| &mut t.clips) {
                c.media = Some(0);
            }
            v.click(W, H, pos2(620.0, 225.0));
            v.released();
        }
    }
    v
}

struct Look {
    ctx: egui::Context,
    es: lang::Words,
    /// What reads the same, and where it was seen first.
    same: BTreeMap<String, String>,
    looked: usize,
}

impl Look {
    fn at(&mut self, name: &str, v: &View) {
        lang::set(None);
        let en = painted(&self.ctx, v);
        lang::set(Some(lang::read(None, "es").unwrap()));
        let es = painted(&self.ctx, v);
        if let Ok(to) = std::env::var("SHOT") {
            let file = name.replace(|c: char| !c.is_ascii_alphanumeric(), "-");
            if to.split(',').skip(1).any(|w| file.contains(w)) {
                let c = aae_native_ui::render_view(W as usize, H as usize, 1.0, v);
                let png = aae_native_ui::encode_png(W as u32, H as u32, &c.to_rgba());
                let dir = to.split(',').next().unwrap();
                std::fs::write(format!("{dir}/{file}.png"), png).unwrap();
            }
        }
        lang::set(None);
        self.looked += 1;
        for s in es.into_iter().filter(|s| reads(s) && en.contains(s)) {
            self.same.entry(s).or_insert_with(|| name.to_string());
        }
    }

    fn says(&mut self, name: &str, s: &str) {
        if reads(s) && self.es.get(s).is_none_or(|t| t == s) {
            self.same.entry(s.into()).or_insert_with(|| name.into());
        }
    }

    fn rows(&mut self, name: &str, rows: &[Item]) {
        for r in rows {
            self.says(name, &r.label);
            self.rows(name, &r.sub);
        }
    }
}

#[test]
fn every_screen_is_in_spanish() {
    let mut look = Look {
        ctx: egui::Context::default(),
        es: lang::read(None, "es").unwrap(),
        same: BTreeMap::new(),
        looked: 0,
    };
    aae_native_ui::theme::install_fonts(&look.ctx);
    let _ = painted(&look.ctx, &start("mt"));
    for state in ["empty", "mt", "wave"] {
        look.at(state, &start(state));
        let menus = start(state).live_menus().to_vec();
        let mut commands = Vec::new();
        for m in &menus {
            look.says("menu bar", &m.label);
            let subs = m.subs.iter().map(|(k, d)| (m.sub_path(k), d));
            for (sub, d) in std::iter::once((String::new(), &m.dropdown)).chain(subs) {
                let at = match sub.as_str() {
                    "" => m.label.clone(),
                    s => format!("{} > {s}", m.label),
                };
                for r in d.rows.iter().filter(|r| r.kind != Kind::Sep) {
                    look.says(&at, &r.label);
                    if r.kind == Kind::Item && !r.disabled {
                        commands.push(format!("{at} > {}", r.label));
                    }
                }
            }
        }
        for c in commands {
            let mut v = start(state);
            // The guide is a text of its own and stays in English for now.
            if c == "Help > User Guide" {
                continue;
            }
            v.choose(&c, W, H);
            look.at(&format!("{state}: {c}"), &v);
        }
        for target in [
            "clip",
            "track-header",
            "bus",
            "lane",
            "ruler",
            "marker",
            "marker-row",
            "cue-row",
            "wave",
            "wave-ruler",
            "files",
            "file",
            "files-blank",
            "voice-slot",
            "head-slot",
            "levels",
            "quickpass",
            "drive",
            "vc-presets",
            "vc-delete",
            "library",
        ] {
            let mut v = start(state);
            v.open_context(target, pos2(400.0, 300.0));
            let rows = v.context.as_ref().map(|c| c.rows.clone());
            look.rows(
                &format!("{state}: right-click {target}"),
                &rows.unwrap_or_default(),
            );
        }
        // What shows when the pointer rests on something.
        let v = start(state);
        for (x, y) in (0..160).flat_map(|x| (0..90).map(move |y| (x, y))) {
            if let Some(s) = v.hint_at(W, H, pos2(x as f32 * 10.0 + 4.0, y as f32 * 10.0 + 4.0)) {
                look.says(&format!("{state}: hint"), &s);
            }
        }
    }
    let meant: BTreeSet<&str> = include_str!("data/same-in-spanish.txt").lines().collect();
    let left: Vec<String> = look
        .same
        .iter()
        .filter(|(s, _)| !meant.contains(s.replace('\n', " ").as_str()))
        .map(|(s, at)| format!("{}\t[{at}]", s.replace('\n', " ")))
        .collect();
    if let Ok(to) = std::env::var("LEFT") {
        std::fs::write(to, left.join("\n")).unwrap();
    }
    assert!(look.looked > 500, "{} screens", look.looked);
    assert!(
        left.is_empty(),
        "{} in English:\n{}",
        left.len(),
        left.join("\n")
    );
}
