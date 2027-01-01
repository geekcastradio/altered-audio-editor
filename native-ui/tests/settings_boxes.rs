// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The boxes on the Settings pages have room above their name and under it.
#![cfg(feature = "media")]

use aae_native_ui::dialogs::{dialog_for, Op};
use aae_native_ui::shell::{Scene, View};

const PAGES: [&str; 18] = [
    "General",
    "Appearance",
    "Time Display",
    "Audio Devices",
    "Channel Routing",
    "Playback and Recording",
    "Video",
    "Multitrack",
    "Effects",
    "Loudness",
    "Music Remover",
    "Network Library",
    "Autosave",
    "Session Media",
    "Cache and Files",
    "Backup and Restore",
    "Privacy",
    "MCP and Tools",
];

#[test]
fn a_box_has_room_around_its_name() {
    let mut boxes = 0;
    for scene in [Scene::Multitrack, Scene::Waveform] {
        // The Music Remover page is drawn by its own code, not from what was recorded.
        for page in PAGES.into_iter().filter(|p| *p != "Music Remover") {
            let Some(d) = dialog_for(scene, &format!("Edit > Settings > {page}")) else {
                continue;
            };
            for w in d.ops.windows(3) {
                let [Op::Rect { x, y, w, h, .. }, Op::Stroke { y: edge, h: eh, .. }, Op::Text { y: name, wt, .. }] =
                    w
                else {
                    continue;
                };
                if *h < 40.0 || *w < 600.0 || *wt < 600.0 {
                    continue;
                }
                boxes += 1;
                assert_eq!((edge, eh), (y, h), "{page}");
                assert!(
                    name - y >= 6.0,
                    "{page}: the name is {} under the top",
                    name - y
                );
                // Everything that starts in the box ends in it, with room under it.
                for o in &d.ops {
                    if let Op::Radio {
                        x: ox,
                        y: oy,
                        h: oh,
                        ..
                    }
                    | Op::Check {
                        x: ox,
                        y: oy,
                        h: oh,
                        ..
                    } = o
                    {
                        if ox > x && oy > y && *oy < y + h {
                            assert!(oy + oh + 8.0 <= y + h, "{page}: a line against the bottom");
                            assert!(oy - name >= 26.0, "{page}: a line against the name");
                        }
                    }
                }
            }
        }
    }
    assert!(boxes >= 24, "{boxes}");
}

/// Pictures of every page, with SHOT set to a folder.
#[test]
fn pictures_of_the_pages() {
    let Ok(to) = std::env::var("SHOT") else {
        return;
    };
    for page in PAGES {
        let mut v = View::demo(Scene::Multitrack);
        v.choose(&format!("Edit > Settings > {page}"), 1600.0, 900.0);
        let img = aae_native_ui::render_view(1600, 900, 1.0, &v).to_rgba();
        let png = aae_native_ui::encode_png(1600, 900, &img);
        std::fs::write(
            std::path::Path::new(&to).join(format!("set {page}.png")),
            png,
        )
        .unwrap();
    }
}
