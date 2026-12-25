// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Drive Manager's list by the keyboard and its right-click menu.
#![cfg(feature = "media")]

use aae_native_ui::drive_panel::{list, ID};
use aae_native_ui::keys::Press;
use aae_native_ui::shell::{Scene, View};

const W: f32 = 1600.0;
const H: f32 = 900.0;

#[test]
fn the_list_is_stepped_opened_and_left_by_the_keyboard() {
    let dir = std::env::temp_dir().join(format!("aae-drive-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("Raw")).unwrap();
    for n in 0..60 {
        std::fs::write(dir.join(format!("take {n:02}.wav")), [0u8; 64]).unwrap();
    }
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.show_panel(ID);
    let found = list(&dir, true);
    assert!(found.as_ref().unwrap()[1].modified.is_some());
    v.drive.listed(dir.clone(), found);
    if let Ok(to) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(W as usize, H as usize, 1.0, &v);
        let png = aae_native_ui::encode_png(W as u32, H as u32, &c.to_rgba());
        std::fs::write(std::path::Path::new(&to).join("drive.png"), png).unwrap();
    }
    let form = v.small_form(ID, v.dock.rect(W, H, ID));
    let first = form.hits_of("drive:row:0").unwrap();
    v.click(W, H, first.center());
    v.released();
    let key = |v: &mut View, key: &str| {
        let press = Press {
            key: key.into(),
            ..Default::default()
        };
        v.key_pressed(&press, W, H);
    };
    for _ in 0..40 {
        key(&mut v, "ArrowDown");
    }
    assert_eq!(v.drive.single().unwrap().name, "take 39.wav");
    let form = v.small_form(ID, v.dock.rect(W, H, ID));
    let row = form.hits_of("drive:row:40").expect("the row is in view");
    assert!(form.panes[0].rect.contains(row.center()));
    key(&mut v, "Space");
    assert!(matches!(v.drive.want_preview, Some(Some(_))));
    key(&mut v, "Enter");
    assert_eq!(v.drive.import, [dir.join("take 39.wav")]);
    key(&mut v, "Backspace");
    assert_eq!(v.drive.want.as_deref(), dir.parent());
    // The menu shows what cannot be done greyed out.
    v.right_click(W, H, row.center());
    let menu = v.context.as_ref().expect("the menu");
    let off = |label: &str| menu.rows.iter().find(|r| r.label == label).unwrap().off;
    assert!(off("Open Folder") && !off("Import to Files"));
    let _ = std::fs::remove_dir_all(dir);
}
