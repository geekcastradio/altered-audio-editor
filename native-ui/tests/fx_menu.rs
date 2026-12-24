// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Effects menu in the Multitrack editor adds to the selected track's Voice Chain.
#![cfg(feature = "media")]

use aae_native_ui::fx_menu::EFFECTS;
use aae_native_ui::shell::{Scene, View};

#[test]
fn every_effect_in_the_menu_adds_to_the_track() {
    let catalog = aae_native_ui::dsp::effects::catalog();
    for (label, id) in EFFECTS {
        assert!(catalog.iter().any(|e| e.id == *id), "{label}: {id}");
        let mut v = View::demo(Scene::Multitrack);
        v.selected_track = Some(0);
        v.selected_clip = None;
        let before = v.tracks[0].chain.len();
        let row = v
            .live_menus()
            .iter()
            .filter(|m| m.label == "Effects")
            .flat_map(|m| m.subs.iter().map(|(k, s)| (m.sub_path(k), s)))
            .find_map(|(path, sub)| {
                let row = sub.rows.iter().find(|r| r.label == *label)?;
                Some((format!("Effects > {path} > {label}"), row.disabled))
            });
        let path = match row {
            Some((path, disabled)) => {
                assert!(!disabled, "{label} is greyed");
                path
            }
            None => format!("Effects > {label}"),
        };
        v.choose(&path, 1600.0, 900.0);
        // It is in the chain at once, or its settings are open to put it there.
        assert!(
            v.tracks[0].chain.len() == before + 1 || v.dialog.is_some(),
            "{label}: {:?}",
            v.chosen
        );
    }
}
