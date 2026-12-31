// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Every place in the menus and in Settings that the User Guide and the welcome send a person to is
//! there, under that name.
#![cfg(feature = "media")]

use aae_native_ui::menus::{steady, Kind};
use aae_native_ui::shell::{Scene, View};

const TEXTS: [(&str, &str); 2] = [
    ("guide.md", include_str!("../assets/guide.md")),
    (
        "welcome-pages.txt",
        include_str!("../assets/welcome-pages.txt"),
    ),
];

fn plain(label: &str) -> String {
    steady(label)
        .trim_end_matches("...")
        .trim_end_matches('…')
        .to_string()
}

/// Every row of every menu as a path, in both editors, with the pages of Settings.
fn places() -> Vec<String> {
    let mut out = Vec::new();
    for scene in [Scene::Multitrack, Scene::Waveform] {
        let mut v = View::demo(scene);
        v.size = (1600.0, 900.0);
        let mut menus = v.live_menus().into_owned();
        aae_native_ui::menus::with_settings(&mut menus);
        for m in &menus {
            let mut add = |under: &str, rows: &[aae_native_ui::menus::Row]| {
                let rows = rows.iter().filter(|r| r.kind != Kind::Sep);
                out.extend(rows.map(|r| format!("{}{under} > {}", m.label, plain(&r.label))));
            };
            add("", &m.dropdown.rows);
            for (k, d) in &m.subs {
                add(&format!(" > {}", m.sub_path(k)), &d.rows);
            }
        }
    }
    out
}

#[test]
fn the_guide_names_places_that_are_there() {
    let places = places();
    if let Ok(to) = std::env::var("PLACES") {
        std::fs::write(to, places.join("\n")).unwrap();
    }
    assert!(places.len() > 400, "{} places", places.len());
    let tops = [
        "File",
        "Edit",
        "Multitrack",
        "Clip",
        "Effects",
        "View",
        "Window",
        "Help",
        "Transport",
        "Settings",
    ];
    let mut wrong = Vec::new();
    for (name, text) in TEXTS {
        for (n, line) in text.lines().enumerate() {
            let line = line.replace("**", "");
            for top in tops {
                let start = format!("{top} > ");
                for (i, _) in line.match_indices(&start) {
                    let before = line[..i].chars().next_back();
                    if before.is_some_and(|c| c.is_alphanumeric()) || line[..i].ends_with("> ") {
                        continue;
                    }
                    let mut said = line[i..].to_string();
                    if top == "Settings" {
                        said = format!("Edit > {said}");
                    }
                    let found = places
                        .iter()
                        .filter(|p| said.starts_with(p.as_str()))
                        .max_by_key(|p| p.len());
                    let deeper = |p: &String| {
                        said[p.len()..].starts_with(" > ") && !p.starts_with("Edit > Settings > ")
                    };
                    if found.is_none_or(deeper) {
                        let words: String = said.chars().take(70).collect();
                        wrong.push(format!("{name}:{}: {words}", n + 1));
                    }
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} places are not there:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
