// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Writes pictures of the native interface, drawn on the processor.
//!
//! Run: `cargo run --release --bin preview -- out-folder` (default `native-ui-pictures`). It
//! writes `default-1600x900.png`, `default-1366x768.png` and `default-1280x720.png`, the same
//! sizes as the web interface's pictures, so each pair can be compared.

use aae_native_ui::{
    encode_png,
    menus::{menus_for, Open},
    render, render_view,
    shell::{Scene, View},
};
use std::path::PathBuf;

/// One picture, as PNG bytes.
fn picture(w: usize, h: usize, scene: Scene) -> Vec<u8> {
    let gamma = std::env::var("TEXT_GAMMA")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1.6);
    encode_png(w as u32, h as u32, &render(w, h, gamma, scene).to_rgba())
}

/// Pictures of every open menu and submenu in three scenes (`MENU_PICTURES=1`), named like the web
/// ones from `reference/menu-dump.cjs`. They are large, so they are not part of the default run.
fn menu_pictures(dir: &std::path::Path) -> std::io::Result<()> {
    let gamma = 1.6;
    for (name, scene) in [
        ("empty", Scene::Empty),
        ("waveform", Scene::Waveform),
        ("multitrack", Scene::Multitrack),
    ] {
        for (m, menu) in menus_for(scene).iter().enumerate() {
            let mut shots = vec![(
                format!("menu-{name}-{m}.png"),
                Open {
                    menu: m,
                    sub: None,
                    deep: None,
                    hover: None,
                },
            )];
            let mut subs: Vec<usize> = menu.subs.keys().filter_map(|k| k.parse().ok()).collect();
            subs.sort_unstable();
            for i in subs {
                shots.push((
                    format!("menu-{name}-{m}-sub{i}.png"),
                    Open {
                        menu: m,
                        sub: Some(i),
                        deep: None,
                        hover: Some((0, i)),
                    },
                ));
            }
            for (file, open) in shots {
                let mut view = View::demo(scene);
                view.open = Some(open);
                let png = encode_png(1600, 900, &render_view(1600, 900, gamma, &view).to_rgba());
                std::fs::write(dir.join(&file), png)?;
            }
        }
    }
    Ok(())
}

fn main() -> std::io::Result<()> {
    let dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "native-ui-pictures".into()),
    );
    std::fs::create_dir_all(&dir)?;
    if std::env::var_os("STATES_PICTURES").is_some() {
        // The demo session with the first track muted, the second soloed, the third armed.
        for (name, scene) in [("multitrack", Scene::Multitrack), ("mixer", Scene::Mixer)] {
            let mut v = View::demo(scene);
            v.tracks[0].muted = true;
            v.tracks[0].volume_db = -6.0;
            v.tracks[1].solo = true;
            v.tracks[2].armed = true;
            v.tracks[2].volume_db = 3.5;
            let png = encode_png(1600, 900, &render_view(1600, 900, 1.6, &v).to_rgba());
            std::fs::write(dir.join(format!("states-{name}.png")), png)?;
        }
        let mut v = View::demo(Scene::Waveform);
        v.selection = Some((96_000.0, 240_000.0));
        let png = encode_png(1600, 900, &render_view(1600, 900, 1.6, &v).to_rgba());
        std::fs::write(dir.join("states-waveform-selection.png"), png)?;
        return Ok(());
    }
    if std::env::var_os("PANEL_PICTURES").is_some() {
        // The left bottom group with each of its tabs in front.
        for name in ["voice-chain", "batch-convert", "quickpass"] {
            let mut v = View::demo(Scene::Multitrack);
            v.show_panel(name);
            let png = encode_png(1600, 900, &render_view(1600, 900, 1.6, &v).to_rgba());
            std::fs::write(dir.join(format!("panel-{name}.png")), png)?;
        }
        return Ok(());
    }
    if std::env::var_os("DIALOG_PICTURES").is_some() {
        // Every dialog of the web interface's dump, drawn over the matching scene.
        for (name, scene) in [
            ("waveform", Scene::Waveform),
            ("multitrack", Scene::Multitrack),
        ] {
            for key in aae_native_ui::dialogs::choices(scene) {
                let mut v = View::demo(scene);
                v.dialog = Some(key.to_string());
                let slug: String = key
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                    .collect();
                let png = encode_png(1600, 900, &render_view(1600, 900, 1.6, &v).to_rgba());
                std::fs::write(dir.join(format!("dialog-{name}-{slug}.png")), png)?;
            }
        }
        return Ok(());
    }
    if std::env::var_os("CONTEXT_PICTURES").is_some() {
        // Every right-click menu of the web interface's dump, opened where the web one opened,
        // with the pointer resting on each submenu's row.
        let dump: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string("data/context-dump.json").unwrap())
                .unwrap();
        for (name, entry) in dump.as_object().unwrap() {
            let at = entry["at"].as_array().unwrap();
            let at = egui::pos2(
                at[0].as_f64().unwrap() as f32,
                at[1].as_f64().unwrap() as f32,
            );
            let mut shots = vec![(format!("context-{name}.png"), None)];
            if let Some(subs) = entry["subs"].as_object() {
                for k in subs.keys() {
                    shots.push((
                        format!("context-{name}-sub{k}.png"),
                        k.parse::<usize>().ok(),
                    ));
                }
            }
            for (file, sub) in shots {
                let mut v = View::demo(Scene::Multitrack);
                v.context = aae_native_ui::context::open(name, at);
                if let (Some(c), Some(i)) = (v.context.as_mut(), sub) {
                    c.sub = Some(i);
                    c.hover = Some((false, i));
                }
                let png = encode_png(1600, 900, &render_view(1600, 900, 1.6, &v).to_rgba());
                std::fs::write(dir.join(file), png)?;
            }
        }
        return Ok(());
    }
    if std::env::var_os("MENU_PICTURES").is_some() {
        return menu_pictures(&dir);
    }
    for (name, scene) in [
        ("default", Scene::Empty),
        ("waveform", Scene::Waveform),
        ("multitrack", Scene::Multitrack),
        ("mixer", Scene::Mixer),
    ] {
        for (w, h) in [(1600, 900), (1366, 768), (1280, 720)] {
            let path = dir.join(format!("{name}-{w}x{h}.png"));
            std::fs::write(&path, picture(w, h, scene))?;
            println!("wrote {}", path.display());
        }
    }
    Ok(())
}
