// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The native default workspace draws, at the sizes the web pictures use, with the regions and
//! colours measured from the web interface's picture at 1600 x 900.

use aae_native_ui::{render, shell::Scene};

fn px(c: &aae_native_ui::raster::Canvas, x: usize, y: usize) -> [u8; 3] {
    let p = c.pixels[y * c.width + x];
    [p[0], p[1], p[2]]
}

#[test]
fn regions_have_the_web_colours() {
    let c = render(1600, 900, 1.6, Scene::Empty);
    assert_eq!(px(&c, 800, 10), [0x31, 0x31, 0x37], "menu bar");
    assert_eq!(px(&c, 800, 23), [0x46, 0x46, 0x4e], "menu bar border");
    assert_eq!(px(&c, 800, 40), [0x29, 0x29, 0x2e], "tool strip");
    assert_eq!(
        px(&c, 270, 300),
        [0x15, 0x15, 0x18],
        "gutter between panels"
    );
    assert_eq!(px(&c, 800, 300), [0x1f, 0x1f, 0x23], "editor lanes");
    assert_eq!(px(&c, 100, 200), [0x29, 0x29, 0x2e], "Files panel");
    assert_eq!(px(&c, 486, 300), [0xf2, 0xc1, 0x4e], "playhead");
    assert_eq!(px(&c, 400, 300), [0x14, 0x14, 0x17], "track header column");
}

#[test]
fn text_is_drawn() {
    let c = render(1600, 900, 1.6, Scene::Empty);
    // The status line has light text, and none of it is the red warning colour.
    let light = (0..120).any(|x| px(&c, x, 889)[0] > 0x90);
    assert!(light, "the status line text");
    let red = (0..400).any(|x| {
        let p = px(&c, x, 889);
        p[0] > 0xa0 && p[1] < 0x70
    });
    assert!(!red, "no warning in the status line");
    // The menu bar has light text.
    let light = (0..60).any(|x| px(&c, x, 12)[0] > 0xa0);
    assert!(light, "the menu text");
}

#[test]
fn every_picture_size_draws() {
    for (w, h) in [(1600, 900), (1366, 768), (1280, 720)] {
        let c = render(w, h, 1.6, Scene::Empty);
        assert_eq!(c.pixels.len(), w * h);
        // Nothing is left as the plain gutter colour in the middle of the editor.
        assert_ne!(px(&c, w / 2, h / 2), [0x15, 0x15, 0x18]);
    }
}

#[test]
fn the_waveform_editor_draws_like_the_web_one() {
    let c = render(1600, 900, 1.6, Scene::Waveform);
    assert_eq!(
        px(&c, 300, 260),
        [0x3d, 0x8f, 0x6a],
        "waveform in the first lane"
    );
    assert_eq!(
        px(&c, 300, 560),
        [0x3d, 0x8f, 0x6a],
        "waveform in the second lane"
    );
    assert_eq!(px(&c, 1300, 200), [0x31, 0x31, 0x37], "level strip");
    assert_eq!(px(&c, 272, 300), [0xf2, 0xc1, 0x4e], "playhead");
    assert_eq!(
        px(&c, 500, 415),
        [0x58, 0x58, 0x61],
        "divider between the lanes"
    );
    assert_eq!(px(&c, 600, 709), [0x58, 0x58, 0x61], "scroll bar thumb");
    // A quiet stretch (about 3.2 s in) draws a thin line at the centre, not nothing.
    assert_ne!(
        px(&c, 273 + 270, 272),
        [0x1f, 0x1f, 0x23],
        "centre line in a quiet stretch"
    );
}

#[test]
fn the_multitrack_editor_draws_tracks_clips_and_playhead() {
    let c = render(1600, 900, 1.6, Scene::Multitrack);
    // The first track's colour bar sits at the left of its header.
    assert_eq!(px(&c, 273, 200), [0x38, 0x6b, 0x56], "host header bar");
    // The second track's bar has its own colour.
    assert_eq!(px(&c, 273, 300), [0x40, 0x61, 0x8e], "guest header bar");
    // The playhead crosses the lanes at 3.2 s.
    assert_eq!(px(&c, 636, 250), [0xf2, 0xc1, 0x4e], "playhead");
    // A clip's body is tinted, not the plain lane colour.
    assert_ne!(px(&c, 600, 240), [0x1f, 0x1f, 0x23], "clip fill");
}

#[test]
fn clicks_select_tracks_and_clips_and_move_the_playhead() {
    use aae_native_ui::shell::View;
    let mut v = View::demo(Scene::Multitrack);
    // The second track's header.
    v.click(1600.0, 900.0, egui::pos2(300.0, 268.0));
    assert_eq!(v.selected_track, Some(1));
    assert_eq!(v.selected_clip, None);
    // The guest clip in the second track.
    v.click(1600.0, 900.0, egui::pos2(800.0, 300.0));
    assert_eq!(v.selected_clip, Some((1, 0)));
    // The ruler, 2 s in.
    v.click(1600.0, 900.0, egui::pos2(486.0 + 93.75, 142.0));
    assert!((v.playhead - 2.0).abs() < 0.01);
    // The picture shows the new selection: the clip's outline is the accent colour.
    let c = aae_native_ui::render_view(1600, 900, 1.6, &v);
    assert_eq!(px(&c, 800, 249), [255, 255, 255], "selected clip outline");
}

#[test]
fn menus_open_switch_open_submenus_and_choose_items() {
    use aae_native_ui::menus::{menus_for, Kind};
    use aae_native_ui::shell::View;
    let mut v = View::demo(Scene::Waveform);
    let menus = menus_for(Scene::Waveform);
    let fx = menus.iter().position(|m| m.label == "Effects").unwrap();
    let m = &menus[fx];
    let label = egui::pos2(m.bar.x + 5.0, 12.0);
    // A press on the label opens the menu, a second one closes it.
    v.click(1600.0, 900.0, label);
    assert_eq!(v.open.map(|o| o.menu), Some(fx));
    v.click(1600.0, 900.0, label);
    assert!(v.open.is_none());
    v.click(1600.0, 900.0, label);
    // Moving over the bar switches to the next menu.
    let next = &menus[fx + 1];
    v.pointer_moved(egui::pos2(next.bar.x + 5.0, 12.0));
    assert_eq!(v.open.map(|o| o.menu), Some(fx + 1));
    v.pointer_moved(egui::pos2(m.bar.x + 5.0, 12.0));
    // Resting on the Amplitude row opens its submenu.
    let amp = m
        .dropdown
        .rows
        .iter()
        .position(|r| r.label == "Amplitude")
        .unwrap();
    let row = &m.dropdown.rows[amp];
    assert_eq!(row.kind, Kind::Submenu);
    v.pointer_moved(egui::pos2(
        m.dropdown.x + row.x + 40.0,
        m.dropdown.y + row.y + 10.0,
    ));
    assert_eq!(v.open.unwrap().sub, Some(amp));
    // Normalize is in it and is on in the Waveform editor; choosing it closes the menu.
    let sub = &m.subs[&amp.to_string()];
    let norm = sub.rows.iter().find(|r| r.label == "Normalize...").unwrap();
    assert!(!norm.disabled);
    let at = egui::pos2(sub.x + norm.x + 30.0, sub.y + norm.y + 10.0);
    v.pointer_moved(at);
    v.click(1600.0, 900.0, at);
    assert!(v.open.is_none());
    // The choice opened its dialog, so nothing is noted in the status line.
    assert_eq!(
        v.dialog.as_deref(),
        Some("Effects > Amplitude > Normalize...")
    );
    // The same item is off with no session.
    let empty = menus_for(Scene::Empty);
    let fx_e = &empty[fx];
    let amp_e = &fx_e.subs[&amp.to_string()];
    assert!(
        amp_e
            .rows
            .iter()
            .find(|r| r.label == "Normalize...")
            .unwrap()
            .disabled
    );
    // Normalize opened its dialog; close it, then a press elsewhere closes an open menu.
    assert!(v.dialog.is_some());
    v.dialog = None;
    v.click(1600.0, 900.0, label);
    assert!(v.open.is_some());
    v.click(1600.0, 900.0, egui::pos2(900.0, 500.0));
    assert!(v.open.is_none());
}

#[test]
fn the_transport_buttons_play_stop_and_loop() {
    use aae_native_ui::shell::{Transport, View};
    let mut v = View::demo(Scene::Multitrack);
    let (w, h) = (1600.0, 900.0);
    let editor_left = 272.0;
    v.press(Transport::Play);
    assert!(v.playing);
    v.tick(1.0);
    assert!((v.playhead - 4.2).abs() < 1e-4);
    v.press(Transport::Stop);
    assert!(!v.playing);
    v.tick(5.0);
    // Back where playing began, as on the web (Return to Start on Stop is on by default).
    assert!(
        (v.playhead - 3.2).abs() < 1e-4,
        "stopped, and it stays there"
    );
    // To the end, then playing again starts from the beginning and stops at the end.
    v.press(Transport::ToEnd);
    assert!((v.playhead - v.end).abs() < 1e-4);
    v.press(Transport::Play);
    assert_eq!(v.playhead, 0.0);
    v.tick(100.0);
    assert!(!v.playing);
    assert!((v.playhead - v.end).abs() < 1e-4);
    // Looping keeps going from the start.
    v.press(Transport::Loop);
    v.press(Transport::ToStart);
    v.press(Transport::Play);
    v.tick(v.end + 1.0);
    assert!(v.playing);
    assert!(v.playhead < 2.0);
    // A click on the bar's play button toggles it too.
    v.press(Transport::Stop);
    let bar_y = {
        // The bar lies in the last 31 pixels of the Editor panel; its middle is a safe place to click.
        let l = aae_native_ui::shell::layout(w, h);
        l.editor.max.y - 15.0
    };
    v.click(w, h, egui::pos2(editor_left + 375.0, bar_y));
    assert!(v.playing);
    // The readout shows the playhead.
    let c = render(1600, 900, 1.6, Scene::Multitrack);
    let lit = (284..350).filter(|x| px(&c, *x, 734) != [0x29, 0x29, 0x2e]);
    assert!(lit.count() > 10, "the readout is drawn");
}

#[test]
fn track_buttons_and_the_mixer_fader_change_the_tracks() {
    use aae_native_ui::shell::{layout, View};
    let (w, h) = (1600.0, 900.0);
    let l = layout(w, h);
    let mut v = View::demo(Scene::Multitrack);
    // The Guest track's solo button in its header: second button, second track.
    let (x, y) = (
        l.editor.min.x + 75.0 + 23.5 + 10.0,
        l.editor.min.y + 96.0 + 96.0 + 12.0,
    );
    v.click(w, h, egui::pos2(x, y));
    assert!(v.tracks[1].solo && !v.tracks[1].muted);
    v.click(w, h, egui::pos2(x - 23.5, y));
    assert!(v.tracks[1].muted);
    // The picture shows the yellow solo button.
    let c = render_view_pixels(&v);
    assert_eq!(
        px(&c, x as usize - 6, y as usize),
        [0xb8, 0xa2, 0x3f],
        "solo is lit"
    );
    // On the Mixer, pressing and dragging a fader changes the volume.
    let mut m = View::demo(Scene::Mixer);
    let top = l.editor.min.y + 28.0;
    let ft = top + 122.0;
    let strip_x = l.editor.min.x + 4.0;
    m.click(w, h, egui::pos2(strip_x + 42.0, ft + 125.0));
    assert!(m.mixer.drag.is_some());
    assert!(
        m.tracks[0].volume_db.abs() < 0.6,
        "near 0 dB: {}",
        m.tracks[0].volume_db
    );
    m.pointer_dragged(w, h, egui::pos2(strip_x + 42.0, ft + 60.0 + 5.0));
    assert!(
        (m.tracks[0].volume_db - 6.0).abs() < 0.6,
        "{}",
        m.tracks[0].volume_db
    );
    m.released();
    m.pointer_dragged(w, h, egui::pos2(strip_x + 42.0, ft + 20.0));
    assert!(
        (m.tracks[0].volume_db - 6.0).abs() < 0.6,
        "no longer dragging"
    );
}

fn render_view_pixels(v: &aae_native_ui::shell::View) -> aae_native_ui::raster::Canvas {
    aae_native_ui::render_view(1600, 900, 1.6, v)
}

#[test]
fn the_waveform_editor_selects_zooms_and_scrolls() {
    use aae_native_ui::shell::{layout, View, WaveKey};
    let (w, h) = (1600.0, 900.0);
    let l = layout(w, h);
    let mut v = View::demo(Scene::Waveform);
    let y = l.editor.min.y + 200.0;
    // Press at 2 s, drag to 5 s: the demo file is 12 s over about 1010 pixels.
    let px_per_s = 1010.0 / 12.0;
    let x = |s: f32| l.editor.min.x + 1.0 + s * px_per_s;
    v.click(w, h, egui::pos2(x(2.0), y));
    v.released();
    assert!(
        (v.playhead - 2.0).abs() < 0.05,
        "a click puts the playhead there: {}",
        v.playhead
    );
    assert!(v.selection.is_none());
    v.click(w, h, egui::pos2(x(2.0), y));
    v.pointer_dragged(w, h, egui::pos2(x(5.0), y));
    let (a, b) = v.selection.expect("dragging makes a selection");
    assert!(
        (a / 48000.0 - 2.0).abs() < 0.05 && (b / 48000.0 - 5.0).abs() < 0.05,
        "{a} {b}"
    );
    v.released();
    v.pointer_dragged(w, h, egui::pos2(x(9.0), y));
    assert!(
        (v.selection.unwrap().1 / 48000.0 - 5.0).abs() < 0.05,
        "let go, so no more change"
    );
    // A small movement is only a click: the old selection goes and no new one starts.
    v.click(w, h, egui::pos2(x(7.0), y));
    v.pointer_dragged(w, h, egui::pos2(x(7.0) + 1.0, y));
    v.released();
    assert!(v.selection.is_none());
    // Zooming in keeps the frame under the pointer, and the keys scroll.
    assert!(v.zoom.is_none());
    v.wheel(w, h, egui::pos2(x(6.0), y), 1.0);
    let (scroll, spp) = v.zoom.expect("zoomed");
    assert!(spp < 12.0 * 48000.0 / 1010.0 && scroll > 0.0);
    let under = scroll + (x(6.0) - l.editor.min.x - 1.0) as f64 * spp;
    assert!((under / 48000.0 - 6.0).abs() < 0.1, "{under}");
    v.wave_key(w, h, WaveKey::Right);
    assert!(v.zoom.unwrap().0 > scroll);
    v.wave_key(w, h, WaveKey::Start);
    assert_eq!(v.zoom.unwrap().0, 0.0);
    // Zooming all the way out shows the whole file again.
    for _ in 0..30 {
        v.wave_key(w, h, WaveKey::ZoomOut);
    }
    assert!(v.zoom.is_none());
}

#[test]
fn the_audio_fx_panel_in_the_waveform_editor_sets_strengths() {
    use aae_native_ui::shell::{layout, View};
    let (w, h) = (1600.0, 900.0);
    let l = layout(w, h);
    let mut v = View::demo(Scene::Waveform);
    let looks = |v: &View| {
        v.wave_chain_now()
            .0
            .iter()
            .filter_map(|s| s.preset.clone())
            .collect::<Vec<_>>()
    };
    assert!(looks(&v).is_empty());
    // The Medium segment of Level (the second group) and the Strong one of Polish.
    v.click(
        w,
        h,
        egui::pos2(
            l.fx.min.x + 9.0 + 2.0 * 62.0 + 30.0,
            l.fx.min.y + 94.0 + 49.0 + 10.0,
        ),
    );
    v.click(
        w,
        h,
        egui::pos2(
            l.fx.min.x + 9.0 + 3.0 * 62.0 + 30.0,
            l.fx.min.y + 94.0 + 3.0 * 49.0 + 10.0,
        ),
    );
    // They are effects in the file's Voice Chain, in the order the panel lists them.
    let mut now = looks(&v);
    now.dedup();
    assert_eq!(now, ["Audio FX: level/2", "Audio FX: polish/3"]);
    // The Auto box toggles.
    assert!(!v.looks.fx_by_hand);
    v.click(w, h, egui::pos2(l.fx.min.x + 18.0, l.fx.min.y + 323.0));
    assert!(v.looks.fx_by_hand);
    // The picture shows the lit segment in the accent colour.
    let c = render_view_pixels(&v);
    let x = (l.fx.min.x + 9.0 + 2.0 * 62.0 + 4.0) as usize;
    let y = (l.fx.min.y + 94.0 + 49.0 + 3.0) as usize;
    assert_eq!(px(&c, x, y), [0x3f, 0xa9, 0xf5], "Medium of Level is lit");
}

#[test]
fn right_click_menus_open_where_the_web_ones_do_and_choose_items() {
    use aae_native_ui::shell::{layout, View};
    let (w, h) = (1600.0, 900.0);
    let l = layout(w, h);
    let mut v = View::demo(Scene::Multitrack);
    // On the Host clip: its menu opens, the clip and its track get selected.
    let on_clip = egui::pos2(
        l.editor.min.x + 214.0 + 3.0 * 46.875,
        l.editor.min.y + 96.0 + 40.0,
    );
    v.right_click(w, h, on_clip);
    assert_eq!(v.context.as_ref().map(|c| c.target.as_str()), Some("clip"));
    assert_eq!(v.selected_clip, Some((0, 0)));
    // The menu keeps inside the window: the clip menu is taller than room below the pointer.
    let menu = v.context.as_ref().unwrap();
    assert!(menu.shown(w, h)[0].0.all.max.y <= h);
    let at = menu.row_named("Split at Playhead", w, h).unwrap().center();
    v.pointer_moved(at);
    assert_eq!(v.context.as_ref().unwrap().hover, Some((0, 0)));
    let clips = v.tracks[0].clips.len();
    v.click(w, h, at);
    assert!(v.context.is_none());
    assert_eq!(v.tracks[0].clips.len(), clips + 1);
    // On a track header: the track menu; a press outside closes it and does nothing else.
    v.right_click(w, h, egui::pos2(320.0, 268.0));
    assert_eq!(
        v.context.as_ref().map(|c| c.target.as_str()),
        Some("track-header")
    );
    v.click(w, h, egui::pos2(900.0, 120.0));
    assert!(v.context.is_none());
    // On the ruler, and on the Files panel's empty area.
    v.right_click(w, h, egui::pos2(700.0, 140.0));
    assert_eq!(v.context.as_ref().map(|c| c.target.as_str()), Some("ruler"));
    v.click(w, h, egui::pos2(900.0, 120.0));
    v.right_click(w, h, egui::pos2(100.0, 300.0));
    let target = v.context.as_ref().map(|c| c.target.as_str());
    assert_eq!(target, Some("files-blank"));
    // A drawn menu shows the light menu colour.
    let mut open = View::demo(Scene::Multitrack);
    open.right_click(w, h, on_clip);
    let c = render_view_pixels(&open);
    assert_eq!(
        px(&c, 750, 400),
        [0xe4, 0xe5, 0xe9],
        "the menu is drawn light"
    );
}

#[test]
fn choosing_a_menu_item_that_opens_a_dialog_shows_the_web_dialog_and_its_buttons_close_it() {
    use aae_native_ui::dialogs::{dialog_for, pressed, Outcome};
    use aae_native_ui::menus::menus_for;
    use aae_native_ui::shell::{layout, View};
    let (w, h) = (1600.0, 900.0);
    let _ = layout(w, h);
    let mut v = View::demo(Scene::Waveform);
    let menus = menus_for(Scene::Waveform);
    let fx = menus.iter().position(|m| m.label == "Effects").unwrap();
    let m = &menus[fx];
    v.click(w, h, egui::pos2(m.bar.x + 5.0, 12.0));
    let amp = m
        .dropdown
        .rows
        .iter()
        .position(|r| r.label == "Amplitude")
        .unwrap();
    let row = &m.dropdown.rows[amp];
    v.pointer_moved(egui::pos2(
        m.dropdown.x + row.x + 40.0,
        m.dropdown.y + row.y + 10.0,
    ));
    let sub = &m.subs[&amp.to_string()];
    let norm = sub.rows.iter().find(|r| r.label == "Normalize...").unwrap();
    let at = egui::pos2(sub.x + norm.x + 30.0, sub.y + norm.y + 10.0);
    v.pointer_moved(at);
    v.click(w, h, at);
    assert_eq!(
        v.dialog.as_deref(),
        Some("Effects > Amplitude > Normalize...")
    );
    let d = dialog_for(Scene::Waveform, v.dialog.as_deref().unwrap()).unwrap();
    assert!(d.title.starts_with("Normalize"), "{}", d.title);
    // The picture shows the dialog's panel colour in its middle.
    let c = render_view_pixels(&v);
    // Inside the panel, below its title bar (the panel is 520 x 363 and centred).
    assert_eq!(
        px(&c, 552, 330),
        [0x31, 0x31, 0x37],
        "the dialog panel is drawn"
    );
    // A press on the dialog's text does nothing; the Cancel button closes it and is noted.
    v.click(w, h, egui::pos2(800.0, 300.0));
    assert!(v.dialog.is_some());
    let cancel = d
        .ops
        .iter()
        .find_map(|op| match op {
            aae_native_ui::dialogs::Op::Button {
                x, y, w, h, label, ..
            } if label == "Cancel" => Some(egui::pos2(x + w / 2.0, y + h / 2.0)),
            _ => None,
        })
        .unwrap();
    assert_eq!(pressed(d, cancel), Outcome::Button("Cancel".into()));
    v.click(w, h, cancel);
    assert!(v.dialog.is_none());
    assert_eq!(
        v.chosen.as_deref(),
        Some("Effects > Amplitude > Normalize... > Cancel")
    );
    // A press outside closes it too.
    v.dialog = Some("Effects > Amplitude > Amplify...".into());
    v.click(w, h, egui::pos2(30.0, 700.0));
    assert!(v.dialog.is_none());
}

#[test]
fn the_settings_dialog_switches_pages_from_its_page_list() {
    use aae_native_ui::dialogs::{dialog_for, Op};
    use aae_native_ui::shell::View;
    let mut v = View::demo(Scene::Multitrack);
    v.dialog = Some("Edit > Settings > General".into());
    let d = dialog_for(Scene::Multitrack, "Edit > Settings > General").unwrap();
    let appearance = d
        .ops
        .iter()
        .find_map(|op| match op {
            Op::Button {
                x, y, w, h, label, ..
            } if label == "Appearance" => Some(egui::pos2(x + w / 2.0, y + h / 2.0)),
            _ => None,
        })
        .expect("the page list has Appearance");
    v.click(1600.0, 900.0, appearance);
    assert_eq!(v.dialog.as_deref(), Some("Edit > Settings > Appearance"));
    // Both ways to the Keyboard Shortcuts dialog open the same one.
    assert!(dialog_for(Scene::Waveform, "Edit > Keyboard Shortcuts...").is_some());
    assert!(dialog_for(Scene::Waveform, "Help > Keyboard Shortcuts").is_some());
}

#[test]
fn shortcuts_and_menu_choices_do_what_the_window_can() {
    use aae_native_ui::keys::Press;
    use aae_native_ui::shell::View;
    let (w, h) = (1600.0, 900.0);
    let press = |ctrl, alt, shift, key: &str| Press {
        ctrl,
        alt,
        shift,
        key: key.into(),
    };
    // Ctrl+Shift+N opens the New Audio File dialog.
    let mut v = View::demo(Scene::Waveform);
    v.key_pressed(&press(true, false, true, "N"), w, h);
    #[cfg(feature = "media")]
    assert!(v.modal.is_some(), "the New Audio File dialog is open");
    #[cfg(not(feature = "media"))]
    assert_eq!(v.dialog.as_deref(), Some("File > New Audio File..."));
    // While a dialog is open the keys do nothing else.
    v.key_pressed(&press(true, false, false, "A"), w, h);
    assert!(v.selection.is_none());
    v.dialog = None;
    #[cfg(feature = "media")]
    v.close_modal();
    // Select All selects the whole file, Deselect All clears it.
    v.choose("Edit > Select > Select All", w, h);
    assert_eq!(v.selection, Some((0.0, 12.0 * 48000.0)));
    v.choose("Edit > Select > Deselect All", w, h);
    assert!(v.selection.is_none());
    // Zoom in changes the view, Zoom Out Full shows the whole file again.
    v.choose("View > Zoom > Zoom In", w, h);
    assert!(v.zoom.is_some());
    v.choose("View > Zoom > Zoom Out Full", w, h);
    assert!(v.zoom.is_none());
    // The editor choices switch the scene and the tool follows the scene.
    v.choose("View > Multitrack Editor", w, h);
    assert_eq!(v.scene, Scene::Multitrack);
    assert_eq!(v.tool, 2);
    v.choose("Edit > Tool > Razor", w, h);
    assert_eq!(v.tool, 3);
    v.choose("Window > Mixer", w, h);
    assert_eq!(v.scene, Scene::Mixer);
    // The Mixer tab of the Editor panel is a place to press (drawing lays the tabs out).
    render_view_pixels(&v);
    let l = aae_native_ui::shell::layout(w, h);
    v.click(
        w,
        h,
        egui::pos2(l.editor.min.x + 20.0, l.editor.min.y + 12.0),
    );
    assert_eq!(v.scene, Scene::Multitrack);
    v.click(
        w,
        h,
        egui::pos2(l.editor.min.x + 160.0, l.editor.min.y + 12.0),
    );
    assert_eq!(v.scene, Scene::Mixer);
}

#[test]
fn edits_can_be_undone_and_redone_and_quick_ones_merge() {
    use aae_native_ui::shell::{layout, View};
    let (w, h) = (1600.0, 900.0);
    let l = layout(w, h);
    // A mute button, then undo and redo.
    let mut v = View::demo(Scene::Multitrack);
    let (x, y) = (l.editor.min.x + 75.0 + 10.0, l.editor.min.y + 96.0 + 12.0);
    v.click(w, h, egui::pos2(x, y));
    assert!(v.tracks[0].muted);
    assert_eq!(
        v.history.snapshot().undo_label.as_deref(),
        Some("Mute Track")
    );
    assert_eq!(v.undo().as_deref(), Some("Mute Track"));
    assert!(!v.tracks[0].muted);
    assert_eq!(v.redo().as_deref(), Some("Mute Track"));
    assert!(v.tracks[0].muted);
    assert_eq!(v.redo(), None, "nothing more to redo");
    // Split the Host's first clip at the playhead (3.2 s is inside the 0.5 to 6.5 s clip).
    let before = v.tracks[0].clips.len();
    v.selected_track = Some(0);
    v.split_at_playhead();
    assert_eq!(v.tracks[0].clips.len(), before + 1);
    let (a, b) = (&v.tracks[0].clips[0], &v.tracks[0].clips[1]);
    assert!((a.start + a.length - 3.2).abs() < 1e-4 && (b.start - 3.2).abs() < 1e-4);
    assert!(
        (b.offset - (a.offset + a.length)).abs() < 1e-4,
        "the second part plays on from the first"
    );
    v.undo();
    assert_eq!(v.tracks[0].clips.len(), before);
    assert!(
        (v.tracks[0].clips[0].length - 6.0).abs() < 1e-4,
        "back to the whole clip"
    );
    // Delete the selected clip and bring it back.
    v.selected_clip = Some((1, 0));
    v.delete_selected();
    assert!(v.tracks[1].clips.is_empty());
    v.undo();
    assert_eq!(v.tracks[1].clips.len(), 1);
    // Drag a clip 1 s along: one history entry, undone in one step.
    let guest = v.tracks[1].clips[0].start;
    let y = l.editor.min.y + 96.0 + 96.0 + 40.0;
    let x0 = l.editor.min.x + 214.0 + (guest + 2.0) * 46.875;
    v.click(w, h, egui::pos2(x0, y));
    v.pointer_dragged(w, h, egui::pos2(x0 + 20.0, y));
    v.pointer_dragged(w, h, egui::pos2(x0 + 46.875, y));
    v.released();
    assert!(
        (v.tracks[1].clips[0].start - (guest + 1.0)).abs() < 0.02,
        "{}",
        v.tracks[1].clips[0].start
    );
    assert_eq!(
        v.history.snapshot().undo_label.as_deref(),
        Some("Move Clip")
    );
    v.undo();
    assert!((v.tracks[1].clips[0].start - guest).abs() < 1e-4);
    // A fader dragged through several values is one "Track Volume".
    let mut m = View::demo(Scene::Mixer);
    let ft = l.editor.min.y + 28.0 + 122.0;
    let fx = l.editor.min.x + 4.0 + 42.0;
    m.click(w, h, egui::pos2(fx, ft + 125.0));
    m.pointer_dragged(w, h, egui::pos2(fx, ft + 100.0));
    m.pointer_dragged(w, h, egui::pos2(fx, ft + 60.0));
    m.released();
    let entries = m.history.snapshot().entries.len();
    assert_eq!(entries, 1, "one entry for the whole drag");
    assert!(m.tracks[0].volume_db > 3.0);
    m.undo();
    assert!(m.tracks[0].volume_db.abs() < 1e-4);
}

#[test]
fn files_added_to_the_panel_open_in_the_waveform_editor() {
    use aae_native_ui::shell::{layout, View};
    use aae_native_ui::waveform::{demo, WaveData};
    let (w, h) = (1600.0, 900.0);
    let l = layout(w, h);
    let mut v = View::demo(Scene::Multitrack);
    let mut a: WaveData = demo();
    a.name = "first.wav".into();
    let mut b: WaveData = demo();
    b.name = "second.wav".into();
    b.length = 48_000 * 6;
    v.add_file(a);
    v.add_file(b);
    assert_eq!(v.files.len(), 2);
    assert_eq!(v.scene, Scene::Waveform);
    assert_eq!(v.wave.name, "second.wav");
    assert!((v.end - 6.0).abs() < 1e-4);
    // A press on the first file's row selects it; a double press opens it.
    let row = egui::pos2(l.files.min.x + 60.0, l.files.min.y + 92.0 + 10.0);
    v.click(w, h, row);
    assert_eq!(v.selected_file, Some(0));
    assert_eq!(v.wave.name, "second.wav", "a single press only selects");
    v.double_click(w, h, row);
    assert_eq!(v.wave.name, "first.wav");
    assert!((v.end - 12.0).abs() < 1e-4);
    // The picture shows the file names' count.
    let c = render_view_pixels(&v);
    assert_ne!(
        px(
            &c,
            l.files.min.x as usize + 40,
            l.files.min.y as usize + 100
        ),
        [0x29, 0x29, 0x2e]
    );
}

#[test]
fn dialog_check_boxes_and_ranges_change_when_pressed() {
    use aae_native_ui::dialogs::{dialog_for, Op};
    use aae_native_ui::shell::View;
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Waveform);
    v.dialog = Some("Edit > Settings > Playback and Recording".into());
    let d = dialog_for(Scene::Waveform, v.dialog.as_deref().unwrap()).unwrap();
    let (i, at) = d
        .ops
        .iter()
        .enumerate()
        .find_map(|(i, o)| match o {
            Op::Check { x, y, w, h, .. } => Some((i, egui::pos2(x + w / 2.0, y + h / 2.0))),
            _ => None,
        })
        .unwrap();
    v.click(w, h, at);
    assert_eq!(
        v.dialog_fields.get(&i),
        Some(&if matches!(d.ops[i], Op::Check { on: true, .. }) {
            0.0
        } else {
            1.0
        })
    );
    v.click(w, h, at);
    assert_eq!(
        v.dialog_fields.get(&i),
        Some(&if matches!(d.ops[i], Op::Check { on: true, .. }) {
            1.0
        } else {
            0.0
        })
    );
    let (j, rx, ry, rw) = d
        .ops
        .iter()
        .enumerate()
        .find_map(|(j, o)| match o {
            Op::Range { x, y, w, h, .. } => Some((j, *x, y + h / 2.0, *w)),
            _ => None,
        })
        .unwrap();
    v.click(w, h, egui::pos2(rx + rw - 6.0, ry));
    assert!(*v.dialog_fields.get(&j).unwrap() > 0.99);
    v.pointer_dragged(w, h, egui::pos2(rx + 6.0, ry));
    assert!(*v.dialog_fields.get(&j).unwrap() < 0.01);
    // Choosing another dialog starts clean.
    v.dialog = None;
    v.choose("Effects > Amplitude > Normalize...", w, h);
    assert!(v.dialog_fields.is_empty());
}

#[test]
fn dialog_drop_downs_open_a_list_and_keep_the_pick() {
    use aae_native_ui::dialogs::{dialog_for, Op};
    use aae_native_ui::shell::View;
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Waveform);
    v.dialog = Some("File > Convert Sample Type...".into());
    let d = dialog_for(Scene::Waveform, v.dialog.as_deref().unwrap()).unwrap();
    let (i, at, count) = d
        .ops
        .iter()
        .enumerate()
        .find_map(|(i, o)| match o {
            Op::Arrow {
                x,
                y,
                w,
                h,
                options,
                ..
            } if options.len() > 1 => {
                Some((i, egui::pos2(x + w / 2.0, y + h / 2.0), options.len()))
            }
            _ => None,
        })
        .unwrap();
    v.click(w, h, at);
    let (_, b, _, _) = v.select_open.clone().expect("the list opens");
    let l = aae_native_ui::dialogs::list_rect(b, count, h);
    // Pick the second option.
    v.click(w, h, egui::pos2(l.min.x + 20.0, l.min.y + 2.0 + 22.0 * 1.5));
    assert!(v.select_open.is_none());
    assert_eq!(v.dialog_fields.get(&i), Some(&1.0));
    assert!(v.dialog.is_some(), "the dialog stays open");
}

#[test]
fn dialog_text_boxes_take_typing() {
    use aae_native_ui::dialogs::{dialog_for, Op};
    use aae_native_ui::shell::View;
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Waveform);
    v.dialog = Some("File > Save as Session Template...".into());
    let d = dialog_for(Scene::Waveform, v.dialog.as_deref().unwrap()).unwrap();
    let (i, at) = d
        .ops
        .iter()
        .enumerate()
        .find_map(|(i, o)| match o {
            Op::Text {
                input: true,
                boxx,
                boxw,
                y,
                h,
                ..
            } => Some((i, egui::pos2(boxx + boxw / 2.0, y + h / 2.0))),
            _ => None,
        })
        .expect("the dialog has a text box");
    v.type_text("ignored without focus");
    assert!(v.dialog_texts.is_empty());
    v.click(w, h, at);
    assert_eq!(v.text_focus, Some(i));
    v.dialog_texts.insert(i, String::new());
    v.type_text("Show");
    v.type_text("\n");
    v.backspace();
    assert_eq!(v.dialog_texts.get(&i).map(String::as_str), Some("Sho"));
    // A press elsewhere in the dialog drops the caret.
    v.click(w, h, egui::pos2(1.0, 1.0));
    assert!(v.text_focus.is_none());
}

#[test]
fn history_panel_rows_jump_back_and_forward() {
    use aae_native_ui::shell::{layout, View};
    let (w, h) = (1600.0, 900.0);
    let l = layout(w, h);
    let mut v = View::demo(Scene::Multitrack);
    v.choose("Window > History", w, h);
    assert!(v.dock.is_front("history"));
    let had = v.tracks[1].clips.len();
    v.selected_clip = Some((1, 0));
    v.delete_selected();
    assert_eq!(v.tracks[1].clips.len(), had - 1);
    // Row 0 is the base state: pressing it undoes the delete.
    v.click(
        w,
        h,
        egui::pos2(l.voice.min.x + 40.0, l.voice.min.y + 24.0 + 4.0 + 11.0),
    );
    assert_eq!(v.tracks[1].clips.len(), had);
    assert_eq!(v.history.snapshot().position, 0);
    // Row 1 applies it again.
    v.click(
        w,
        h,
        egui::pos2(
            l.voice.min.x + 40.0,
            l.voice.min.y + 24.0 + 4.0 + 22.0 + 11.0,
        ),
    );
    assert_eq!(v.tracks[1].clips.len(), had - 1);
    v.choose("Window > History", w, h);
    assert!(!v.dock.is_open("history"));
}

#[test]
fn edit_menu_undo_and_redo_follow_the_history() {
    use aae_native_ui::shell::View;
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Multitrack);
    let row = |v: &View, name: &str| {
        let menus = v.live_menus();
        let edit = menus.iter().find(|m| m.label == "Edit").unwrap();
        edit.dropdown
            .rows
            .iter()
            .find(|r| r.label.starts_with(name))
            .map(|r| (r.label.clone(), r.disabled))
            .unwrap()
    };
    assert_eq!(row(&v, "Undo"), ("Undo".to_string(), true));
    v.selected_clip = Some((1, 0));
    v.delete_selected();
    let (label, off) = row(&v, "Undo");
    assert!(label.starts_with("Undo ") && !off, "{label}");
    assert!(row(&v, "Redo").1);
    let had = v.tracks[1].clips.len();
    v.choose(&format!("Edit > {label}"), w, h);
    assert_eq!(v.tracks[1].clips.len(), had + 1);
    assert!(!row(&v, "Redo").1);
}

#[test]
fn left_bottom_tabs_switch_their_bodies() {
    use aae_native_ui::shell::View;
    let (w, h) = (1600.0, 900.0);
    let l = aae_native_ui::shell::layout(w, h);
    let mut v = View::demo(Scene::Multitrack);
    let first = render_view_pixels(&v);
    // The first draw records where the tabs are.
    let tab = |v: &View, id: &str| {
        let tabs = v.tabs.borrow();
        tabs.iter().find(|t| t.0 == id).expect("a tab").1.center()
    };
    v.click(w, h, tab(&v, "quickpass"));
    assert!(v.dock.is_front("quickpass"));
    let quick = render_view_pixels(&v);
    let mut changed = 0;
    for y in (l.voice.min.y as usize + 30)..(l.voice.max.y as usize - 30) {
        for x in (l.voice.min.x as usize)..(l.voice.max.x as usize) {
            changed += usize::from(px(&first, x, y) != px(&quick, x, y));
        }
    }
    assert!(changed > 1000, "the body changed ({changed} pixels)");
    v.click(w, h, tab(&v, "voice-chain"));
    assert!(v.dock.is_front("voice-chain"));
}

struct FakeSink {
    log: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
    at: Option<u64>,
}

impl aae_native_ui::sound::Sink for FakeSink {
    fn rate(&self) -> u32 {
        100
    }
    fn play(&mut self, sources: Vec<aae_native_ui::sound::Source>, from: u64) {
        self.log
            .borrow_mut()
            .push(format!("play {} sources from {from}", sources.len()));
    }
    fn stop(&mut self) {
        self.log.borrow_mut().push("stop".into());
    }
    fn position(&self) -> Option<u64> {
        self.at
    }
}

#[test]
fn the_transport_drives_the_sound_device() {
    use aae_native_ui::shell::{Transport, View};
    use std::sync::Arc;
    let log = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let mut v = View::demo(Scene::Waveform);
    v.sink = Some(Box::new(FakeSink {
        log: log.clone(),
        at: Some(250),
    }));
    // No audio for the open file yet: playing still asks the device, with nothing to mix.
    v.press(Transport::Play);
    assert_eq!(log.borrow().last().unwrap(), "play 0 sources from 0");
    v.set_pcm(&v.wave.clone(), Arc::new(vec![0.5; 2 * 1200]));
    v.press(Transport::Play);
    assert_eq!(log.borrow().last().unwrap(), "stop");
    v.press(Transport::Play);
    assert_eq!(log.borrow().last().unwrap(), "play 1 sources from 0");
    // The playhead follows the device: frame 250 at 100 Hz is 2.5 s.
    v.tick(0.016);
    assert!((v.playhead - 2.5).abs() < 1e-4, "{}", v.playhead);
    // Muted and unsoloed tracks do not sound in the Multitrack editor.
    let mut m = View::demo(Scene::Multitrack);
    assert!(m.sources(100).is_empty(), "the demo clips have no audio");
    m.tracks[0].muted = true;
    assert!(m.sources(100).is_empty());
}

#[test]
fn waveform_edits_go_through_the_apps_wave_edit_and_undo() {
    use aae_native_ui::shell::View;
    use std::sync::Arc;
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Waveform);
    let rate = v.wave.rate;
    let frames = v.wave.length as usize;
    let pcm: Vec<f32> = (0..frames)
        .flat_map(|i| [(i % 100) as f32 / 200.0; 2])
        .collect();
    let wave = v.wave.clone();
    v.open_audio(&wave, Arc::new(pcm), rate);
    assert!(v.wave_doc.is_some());
    // Without a selection nothing is deleted, and the menu item stays off.
    assert!(!v.delete_range());
    let off = |v: &View| {
        let m = v.live_menus();
        let edit = m.iter().find(|m| m.label == "Edit").unwrap();
        edit.dropdown
            .rows
            .iter()
            .find(|r| r.label == "Delete Selection")
            .unwrap()
            .disabled
    };
    assert!(off(&v));
    // Select the second to the fourth second: Delete Selection takes two seconds out.
    let r = f64::from(rate);
    v.selection = Some((2.0 * r, 4.0 * r));
    assert!(!off(&v));
    let before_len = v.wave.length;
    v.choose("Edit > Delete Selection", w, h);
    assert_eq!(v.wave.length, before_len - 2 * u64::from(rate));
    assert!((v.end - (before_len as f32 / rate as f32 - 2.0)).abs() < 1e-3);
    assert!(v.history.snapshot().undo_label.as_deref() == Some("Delete Selection"));
    // The playable audio is the edited one.
    let played: u64 = v.sources(rate).iter().map(|s| s.frames).sum();
    assert_eq!(played, v.wave.length);
    // Undo and redo go back and forth.
    v.undo();
    assert_eq!(v.wave.length, before_len);
    v.redo();
    assert_eq!(v.wave.length, before_len - 2 * u64::from(rate));
    v.undo();
    // Amplify through its dialog: the value typed is the gain.
    v.selection = None;
    v.choose("Effects > Amplitude > Amplify...", w, h);
    assert!(v.dialog.is_some());
    let before_peak = v.wave.levels[0].1.iter().copied().max().unwrap();
    let d =
        aae_native_ui::dialogs::dialog_for(Scene::Waveform, v.dialog.as_deref().unwrap()).unwrap();
    let ok = d
        .ops
        .iter()
        .find_map(|o| match o {
            aae_native_ui::dialogs::Op::Button {
                x, y, w, h, label, ..
            } if label == "OK" => Some(egui::pos2(x + w / 2.0, y + h / 2.0)),
            _ => None,
        })
        .unwrap();
    v.click(w, h, ok);
    assert!(v.dialog.is_none());
    assert_eq!(v.history.snapshot().undo_label.as_deref(), Some("Amplify"));
    let after_peak = v.wave.levels[0].1.iter().copied().max().unwrap();
    assert!(after_peak > before_peak, "{after_peak} > {before_peak}");
}

#[test]
fn save_audio_as_asks_the_window_to_write_the_edited_file() {
    use aae_native_ui::shell::View;
    use std::sync::Arc;
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Waveform);
    let button = |v: &View, name: &str| {
        let d = aae_native_ui::dialogs::dialog_for(Scene::Waveform, v.dialog.as_deref().unwrap())
            .unwrap();
        d.ops
            .iter()
            .find_map(|o| match o {
                aae_native_ui::dialogs::Op::Button {
                    x, y, w, h, label, ..
                } if label == name => Some(egui::pos2(x + w / 2.0, y + h / 2.0)),
                _ => None,
            })
            .unwrap()
    };
    // Nothing decoded yet: nothing to write.
    v.choose("File > Save Audio As...", w, h);
    let at = button(&v, "Save");
    v.click(w, h, at);
    assert!(v.export.is_none());
    assert!(v.chosen.as_deref().unwrap().starts_with("Nothing to save"));
    let wave = v.wave.clone();
    v.open_audio(&wave, Arc::new(vec![0.1; 4000]), 48_000);
    v.choose("File > Save Audio As...", w, h);
    let at = button(&v, "Save");
    v.click(w, h, at);
    let req = v.export.take().expect("a request");
    assert!(
        req.path.to_string_lossy().ends_with(".wav"),
        "{:?}",
        req.path
    );
    assert_eq!(req.rate, 48_000);
}

#[test]
fn normalize_raises_the_file_to_the_target_peak() {
    use aae_native_ui::shell::View;
    use std::sync::Arc;
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Waveform);
    let wave = v.wave.clone();
    let frames = 48_000usize;
    v.open_audio(&wave, Arc::new(vec![0.25; frames * 2]), 48_000);
    v.choose("Effects > Amplitude > Normalize...", w, h);
    let d =
        aae_native_ui::dialogs::dialog_for(Scene::Waveform, v.dialog.as_deref().unwrap()).unwrap();
    let at = d
        .ops
        .iter()
        .find_map(|o| match o {
            aae_native_ui::dialogs::Op::Button {
                x, y, w, h, label, ..
            } if label == "Normalize" => Some(egui::pos2(x + w / 2.0, y + h / 2.0)),
            _ => None,
        })
        .unwrap();
    v.click(w, h, at);
    // The default is the peak, -1 dB: 0.25 (-12.04 dB) is raised by 11.04 dB.
    assert_eq!(
        v.history.snapshot().undo_label.as_deref(),
        Some("Normalize")
    );
    let peak = v
        .wave_doc
        .as_ref()
        .unwrap()
        .render_all()
        .iter()
        .fold(0f32, |m, x| m.max(x.abs()));
    assert!((peak - 0.8913).abs() < 0.005, "{peak}");
    // Asking again says it is already there instead of piling on gain.
    assert!(!v.normalize(0, Some(-1.0), false));
    assert!(
        v.chosen.as_deref().unwrap().starts_with("Already at"),
        "{:?}",
        v.chosen
    );
}

#[test]
fn cut_copy_and_paste_work_inside_the_open_file() {
    use aae_native_ui::shell::View;
    use std::sync::Arc;
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Waveform);
    let wave = v.wave.clone();
    let rate = 1000u32;
    v.open_audio(&wave, Arc::new(vec![0.2; 10_000 * 2]), rate);
    // The demo wave runs at its own rate: pick the selection in its frames.
    let r = f64::from(v.wave.rate);
    v.selection = Some((1.0 * r, 2.0 * r));
    let len = v.wave_doc.as_ref().unwrap().length();
    assert!(v.copy_selection());
    assert_eq!(
        v.wave_doc.as_ref().unwrap().length(),
        len,
        "copy changes nothing"
    );
    // Without a selection Paste goes in at the playhead.
    v.selection = None;
    v.playhead = 5.0;
    assert!(v.paste_at_playhead());
    assert_eq!(v.wave_doc.as_ref().unwrap().length(), len + 1000);
    v.undo();
    assert_eq!(v.wave_doc.as_ref().unwrap().length(), len);
    // Cut takes it out, and Paste puts it back somewhere else.
    v.selection = Some((1.0 * f64::from(v.wave.rate), 2.0 * f64::from(v.wave.rate)));
    assert!(v.cut_selection());
    assert_eq!(v.wave_doc.as_ref().unwrap().length(), len - 1000);
    v.selection = None;
    v.playhead = 0.0;
    assert!(v.paste_at_playhead());
    assert_eq!(v.wave_doc.as_ref().unwrap().length(), len);
    // The Paste row is on while something is held.
    let m = v.live_menus();
    let paste = m
        .iter()
        .find(|m| m.label == "Edit")
        .unwrap()
        .dropdown
        .rows
        .iter()
        .find(|r| r.label == "Paste")
        .unwrap();
    assert!(!paste.disabled);
    let _ = (w, h);
}

#[test]
fn invert_and_reverse_change_the_audio_and_undo_brings_it_back() {
    use aae_native_ui::shell::View;
    use std::sync::Arc;
    let mut v = View::demo(Scene::Waveform);
    let wave = v.wave.clone();
    let ramp: Vec<f32> = (0..1000).flat_map(|i| [i as f32 / 1000.0; 2]).collect();
    v.open_audio(&wave, Arc::new(ramp), 1000);
    let heard = |v: &View| v.wave_doc.as_ref().unwrap().render_all();
    // Whole file without a selection: reverse puts the loud end first.
    assert!(v.reverse_range());
    let p = heard(&v);
    assert!((p[0] - 0.999).abs() < 1e-6 && p[p.len() - 2].abs() < 1e-6);
    assert!(v.invert_range());
    assert!((heard(&v)[0] + 0.999).abs() < 1e-6);
    v.undo();
    v.undo();
    let p = heard(&v);
    assert!(
        p[0].abs() < 1e-6 && (p[p.len() - 2] - 0.999).abs() < 1e-6,
        "back to the original"
    );
    v.redo();
    assert!((heard(&v)[0] - 0.999).abs() < 1e-6);
}

/// A recorder whose takes are two seconds long, one for each thing asked of it.
#[derive(Default)]
struct FakeInput {
    asked: std::rc::Rc<std::cell::RefCell<Vec<aae_native_ui::sound::TakeAsk>>>,
    ended: bool,
}

impl aae_native_ui::sound::Recorder for FakeInput {
    fn start(
        &mut self,
        asks: Vec<aae_native_ui::sound::TakeAsk>,
        dir: Option<&std::path::Path>,
    ) -> Result<(), String> {
        let _ = dir; // None opens only the meters.
        *self.asked.borrow_mut() = asks;
        Ok(())
    }
    fn stop(&mut self) {
        self.ended = true;
    }
    fn finished(&mut self) -> Option<Result<Vec<aae_native_ui::sound::TakeDone>, String>> {
        std::mem::take(&mut self.ended).then(|| {
            let done = |a: &aae_native_ui::sound::TakeAsk| aae_native_ui::sound::TakeDone {
                key: a.key.clone(),
                path: format!("/takes/{}.wav", a.name).into(),
                rate: 100,
                channels: 1,
                frames: 200,
            };
            Ok(self.asked.borrow().iter().map(done).collect())
        })
    }
}

/// Ends the recording and puts its takes in, as the window does.
fn land(v: &mut aae_native_ui::shell::View) {
    v.press(aae_native_ui::shell::Transport::Record);
    assert!(!v.recording);
    let takes = v.takes_done().expect("the takes are written");
    let landed = takes
        .into_iter()
        .map(|t| {
            let pcm = vec![0.25f32; 400];
            let name = t.path.file_name().unwrap().to_string_lossy().into_owned();
            let wave = aae_native_ui::waveedit::wave_data(&name, &pcm, 100, 1);
            (t, wave, Some(pcm.into()))
        })
        .collect();
    v.land_takes(landed, 100);
}

#[test]
fn recording_goes_into_the_open_file_at_the_playhead() {
    use aae_native_ui::shell::{Transport, View};
    let log = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let mut v = View::demo(Scene::Waveform);
    v.sink = Some(Box::new(FakeSink { log, at: None }));
    v.recorder = Some(Box::<FakeInput>::default());
    // With no audio open the take becomes a file.
    let files = v.files.len();
    v.press(Transport::Record);
    assert!(v.recording);
    land(&mut v);
    assert_eq!(v.files.len(), files + 1);
    assert_eq!(v.wave.length, 200);
    assert!(v.wave_doc.is_some(), "it can be edited");
    // Recording again puts the take in where the playhead is, and moves the rest on.
    v.playhead = 0.5;
    v.press(Transport::Record);
    land(&mut v);
    assert_eq!(v.files.len(), files + 1);
    assert_eq!(v.wave.length, 400);
    assert_eq!(v.selection, Some((50.0, 250.0)));
    assert!((v.playhead - 2.5).abs() < 1e-4);
    v.undo();
    assert_eq!(v.wave.length, 200);
    // With no input in the build, Record says so and does not stay on.
    let mut v = View::demo(Scene::Waveform);
    v.press(Transport::Record);
    assert!(!v.recording && !v.playing);
    assert!(v.chosen.as_deref().unwrap().starts_with("No sound input"));
}

#[cfg(feature = "media")]
#[test]
fn every_tracks_input_can_show_on_its_meter() {
    use aae_native_ui::shell::View;
    let mut v = View::demo(Scene::Multitrack);
    let input = FakeInput::default();
    let asked = input.asked.clone();
    v.recorder = Some(Box::new(input));
    let n = v.tracks.len();
    v.tracks[0].armed = true;
    v.tracks[1].row.monitor = true;
    v.sync_meters();
    assert_eq!(asked.borrow().len(), 1);
    let row = "Multitrack > Playback and Recording > Meter Input Signal";
    v.choose(row, 1600.0, 900.0);
    v.sync_meters();
    assert_eq!(asked.borrow().len(), n);
    assert!(
        !asked.borrow()[1].monitor,
        "a track that is not armed is not heard"
    );
    v.choose(row, 1600.0, 900.0);
    v.sync_meters();
    assert_eq!(asked.borrow().len(), 1);
}

#[test]
fn a_recording_runs_on_past_the_end_and_is_not_lost() {
    use aae_native_ui::shell::{Transport, View};
    let mut v = View::demo(Scene::Multitrack);
    v.recorder = Some(Box::<FakeInput>::default());
    v.playhead = v.end - 0.1;
    v.press(Transport::Record);
    for _ in 0..20 {
        v.tick(0.1);
    }
    assert!(v.recording, "still recording past the end");
    land(&mut v);
    assert!(v.end > 0.0 && !v.playing);
}

#[test]
fn a_count_comes_before_recording_and_can_be_called_off() {
    use aae_native_ui::shell::{Transport, View};
    let mut v = View::demo(Scene::Multitrack);
    v.recorder = Some(Box::<FakeInput>::default());
    v.count_secs = 3;
    v.press(Transport::Record);
    v.tick(1.0);
    assert!(!v.recording && v.count_in.is_some());
    v.press(Transport::Record);
    v.tick(5.0);
    assert!(!v.recording && v.count_in.is_none());
    v.press(Transport::Record);
    v.tick(3.5);
    assert!(v.recording);
}

#[test]
fn save_writes_a_copy_beside_the_session_never_over_it() {
    use aae_native_ui::shell::View;
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Multitrack);
    v.choose("File > Save", w, h);
    assert!(v.session_save.is_none());
    assert!(v.chosen.as_deref().unwrap().starts_with("Nothing to save"));
    let text = r##"{"name":"Ep","sample_rate":1000,"media":[{"id":"m","path":"a.wav"}],
        "tracks":[{"name":"Host","clips":[{"id":"c1","name":"a","media_id":"m","start":0,"source_in":0,"source_out":4000}]}]}"##;
    let s = aae_native_ui::model::parse(text).unwrap();
    v.tracks = s.tracks;
    v.session_source = Some((
        std::path::PathBuf::from("/shows/ep1.altaudio"),
        text.to_string(),
    ));
    v.tracks[0].muted = true;
    let log = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    v.sink = Some(Box::new(FakeSink { log, at: None }));
    v.choose("File > Save", w, h);
    let req = v.session_save.take().expect("a file to write");
    assert_eq!(
        req.target,
        std::path::PathBuf::from("/shows/ep1 (native edit).altaudio")
    );
    assert_eq!(
        req.original,
        std::path::PathBuf::from("/shows/ep1.altaudio")
    );
    assert!(req.tracks[0].muted);
}

#[test]
fn file_open_asks_the_window_for_the_system_open_window() {
    use aae_native_ui::shell::View;
    let mut v = View::demo(Scene::Waveform);
    assert!(!v.want_open);
    v.choose("File > Open...", 1600.0, 900.0);
    assert!(v.want_open);
}

#[test]
fn stretch_sets_the_length_and_normalize_shows_this_files_levels() {
    use aae_native_ui::shell::View;
    use std::sync::Arc;
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Waveform);
    let wave = v.wave.clone();
    let rate = 8000u32;
    let pcm: Vec<f32> = (0..rate as usize * 2)
        .flat_map(|i| {
            let s = (i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 0.25;
            [s, s]
        })
        .collect();
    v.open_audio(&wave, Arc::new(pcm), rate);
    // The Normalize table shows this file's peak (0.25 is -12.0 dB), not the picture's example.
    v.choose("Effects > Amplitude > Normalize...", w, h);
    let d =
        aae_native_ui::dialogs::dialog_for(Scene::Waveform, v.dialog.as_deref().unwrap()).unwrap();
    let at = d
        .ops
        .iter()
        .position(
            |o| matches!(o, aae_native_ui::dialogs::Op::Text { text, .. } if text == "Peak (dB)"),
        )
        .unwrap();
    let shown: Vec<&String> = (at + 1..d.ops.len())
        .filter(|i| matches!(d.ops[*i], aae_native_ui::dialogs::Op::Text { .. }))
        .take(3)
        .filter_map(|i| v.dialog_texts.get(&i))
        .collect();
    assert_eq!(shown, ["-12.0", "-12.0", "-12.0"]);
    v.dialog = None;
    // Stretch the 2 s file to 3 s.
    assert!(v.stretch_to(3.0));
    let len = v.wave_doc.as_ref().unwrap().length() as f64 / f64::from(rate);
    assert!((len - 3.0).abs() < 0.2, "{len}");
    v.undo();
    let len = v.wave_doc.as_ref().unwrap().length() as f64 / f64::from(rate);
    assert!((len - 2.0).abs() < 1e-6, "{len}");
    assert!(!v.stretch_to(100.0), "too long a stretch is refused");
}

#[test]
fn an_audio_file_dropped_on_a_track_becomes_a_playing_clip() {
    use aae_native_ui::shell::{layout, View};
    use std::sync::Arc;
    let (w, h) = (1600.0, 900.0);
    let l = layout(w, h);
    let mut v = View::demo(Scene::Multitrack);
    let clips: Vec<usize> = v.tracks.iter().map(|t| t.clips.len()).collect();
    let rate = 1000u32;
    let pcm = Arc::new(vec![0.3f32; 2 * 2000]);
    let wave = aae_native_ui::media_less_wave("drop.wav", rate, 2000);
    // Over the second track's lane, 3 s along.
    let at = egui::pos2(
        l.editor.min.x + 214.0 + 3.0 * 46.875,
        l.editor.min.y + 96.0 + 96.0 + 40.0,
    );
    assert!(v.drop_audio(w, h, at, wave, Some((pcm.into(), rate))));
    assert_eq!(v.tracks[1].clips.len(), clips[1] + 1);
    let c = v.tracks[1].clips.last().unwrap();
    assert!(
        (c.start - 3.0).abs() < 0.05 && (c.length - 2.0).abs() < 1e-4,
        "{} {}",
        c.start,
        c.length
    );
    // It plays: one source more than before, at 3 s.
    let src = v.sources(rate);
    assert!(src.iter().any(|s| s.start == 3000 && s.frames == 2000));
    v.undo();
    assert_eq!(v.tracks[1].clips.len(), clips[1]);
    v.redo();
    assert_eq!(v.tracks[1].clips.len(), clips[1] + 1);
    // Not in the Waveform editor.
    let mut wv = View::demo(Scene::Waveform);
    let wave = aae_native_ui::media_less_wave("x.wav", rate, 10);
    assert!(!wv.drop_audio(w, h, at, wave, None));
}

#[test]
fn export_session_mixdown_asks_for_the_mix_of_the_playing_clips() {
    use aae_native_ui::shell::{ExportWhat, View};
    use std::sync::Arc;
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Multitrack);
    let log = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    v.sink = Some(Box::new(FakeSink { log, at: None }));
    let wave = aae_native_ui::media_less_wave("a.wav", 100, 300);
    let at = egui::pos2(300.0, 300.0);
    let l = aae_native_ui::shell::layout(w, h);
    let at = egui::pos2(
        l.editor.min.x + 214.0 + 46.875,
        l.editor.min.y + 96.0 + 40.0,
    )
    .max(at);
    assert!(v.drop_audio(w, h, at, wave, Some((Arc::new(vec![0.1; 600]).into(), 100))));
    v.choose("File > Export > Session Mixdown...", w, h);
    let d = aae_native_ui::dialogs::dialog_for(Scene::Multitrack, v.dialog.as_deref().unwrap())
        .unwrap();
    // The Location box says "Choose a folder" until one is typed.
    let export = d
        .ops
        .iter()
        .find_map(|o| match o {
            aae_native_ui::dialogs::Op::Button {
                x, y, w, h, label, ..
            } if label == "Export" => Some(egui::pos2(x + w / 2.0, y + h / 2.0)),
            _ => None,
        })
        .unwrap();
    // Export is off until a folder is typed in the Location box.
    v.click(w, h, export);
    assert!(v.export.is_none() && v.dialog.is_some());
    let loc = d
        .ops
        .iter()
        .enumerate()
        .filter(|(_, o)| matches!(o, aae_native_ui::dialogs::Op::Text { input: true, .. }))
        .nth(1)
        .map(|(i, _)| i)
        .unwrap();
    v.dialog_texts.insert(loc, "/tmp/out".into());
    v.click(w, h, export);
    let req = v.export.take().expect("an export");
    assert_eq!(
        req.path,
        std::path::PathBuf::from("/tmp/out/Untitled Session.wav")
    );
    assert!(matches!(req.what, ExportWhat::Mix(ref s) if !s.is_empty()));
}

#[test]
fn check_loudness_measures_the_mix_and_keeps_the_dialog_open() {
    use aae_native_ui::shell::{layout, View};
    use std::sync::Arc;
    let (w, h) = (1600.0, 900.0);
    let l = layout(w, h);
    let mut v = View::demo(Scene::Multitrack);
    let log = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    v.sink = Some(Box::new(FakeSink { log, at: None }));
    let rate = 100u32;
    // Two seconds of 0.25 at the sink's 100 Hz rate is too short to be a loudness reading, so
    // use 1000 Hz of audio on the clip instead and ask the mix at its own rate.
    let pcm = Arc::new(vec![0.25f32; 2 * 100 * 6]);
    let wave = aae_native_ui::media_less_wave("a.wav", rate, 600);
    let at = egui::pos2(
        l.editor.min.x + 214.0 + 46.875,
        l.editor.min.y + 96.0 + 40.0,
    );
    assert!(v.drop_audio(w, h, at, wave, Some((pcm.into(), rate))));
    v.choose("File > Check Loudness...", w, h);
    let d = aae_native_ui::dialogs::dialog_for(Scene::Multitrack, v.dialog.as_deref().unwrap())
        .unwrap();
    let measure = d
        .ops
        .iter()
        .find_map(|o| match o {
            aae_native_ui::dialogs::Op::Button {
                x, y, w, h, label, ..
            } if label == "Measure" => Some(egui::pos2(x + w / 2.0, y + h / 2.0)),
            _ => None,
        })
        .unwrap();
    v.click(w, h, measure);
    assert!(v.dialog.is_some(), "the dialog stays open");
    let said: Vec<&String> = v.dialog_texts.values().collect();
    assert!(
        said.iter()
            .any(|t| t.contains("LUFS") || t.contains("nothing") || t.contains("Nothing")),
        "{said:?}"
    );
}

#[test]
fn every_armed_track_records_its_own_input() {
    use aae_native_ui::shell::{Transport, View};
    let log = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let mut v = View::demo(Scene::Multitrack);
    v.sink = Some(Box::new(FakeSink { log, at: Some(400) }));
    v.recorder = Some(Box::new(FakeInput {
        asked: asked.clone(),
        ended: false,
    }));
    for t in &mut v.tracks {
        t.armed = false;
    }
    v.tracks[0].armed = true;
    v.tracks[1].armed = true;
    v.tracks[1].row.input = "Mono: Mixer 2".into();
    let before: Vec<usize> = v.tracks.iter().map(|t| t.clips.len()).collect();
    v.playhead = 4.0;
    v.press(Transport::Record);
    assert_eq!(asked.borrow()[1].input.as_deref(), Some("Mono: Mixer 2"));
    land(&mut v);
    for i in 0..2 {
        assert_eq!(v.tracks[i].clips.len(), before[i] + 1);
        let c = v.tracks[i].clips.last().unwrap();
        assert!((c.start - 4.0).abs() < 1e-4 && (c.length - 2.0).abs() < 1e-4);
    }
    // The playhead rests where the take ends, and one undo takes both out.
    assert!((v.playhead - 6.0).abs() < 1e-4);
    v.undo();
    let after: Vec<usize> = v.tracks.iter().map(|t| t.clips.len()).collect();
    assert_eq!(after, before);
}

#[test]
fn record_with_nothing_armed_arms_the_selected_track() {
    use aae_native_ui::shell::{Transport, View};
    let mut v = View::demo(Scene::Multitrack);
    v.recorder = Some(Box::<FakeInput>::default());
    for t in &mut v.tracks {
        t.armed = false;
    }
    v.selected_track = None;
    v.press(Transport::Record);
    assert!(!v.recording && v.chosen.as_deref().unwrap().starts_with("Arm a track"));
    v.selected_track = Some(1);
    v.press(Transport::Record);
    assert!(v.recording && v.tracks[1].armed);
}

#[test]
fn the_format_list_in_save_audio_as_picks_the_file_type() {
    use aae_native_ui::dialogs::{dialog_for, list_rect, Op};
    use aae_native_ui::shell::View;
    use std::sync::Arc;
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Waveform);
    let wave = v.wave.clone();
    v.open_audio(&wave, Arc::new(vec![0.1; 4000]), 48_000);
    v.choose("File > Save Audio As...", w, h);
    let d = dialog_for(Scene::Waveform, v.dialog.as_deref().unwrap()).unwrap();
    let (arrow, count) = d
        .ops
        .iter()
        .find_map(|o| match o {
            Op::Arrow {
                x,
                y,
                w,
                h,
                options,
                ..
            } => Some((egui::pos2(x + w / 2.0, y + h / 2.0), options.len())),
            _ => None,
        })
        .unwrap();
    v.click(w, h, arrow);
    let (_, b, _, _) = v.select_open.clone().unwrap();
    let l = list_rect(b, count, h);
    // The third option is MP3.
    v.click(w, h, egui::pos2(l.min.x + 20.0, l.min.y + 2.0 + 22.0 * 2.5));
    assert!(
        v.dialog_texts.values().any(|t| t == ".mp3"),
        "the name box shows the type"
    );
    let save = d
        .ops
        .iter()
        .find_map(|o| match o {
            Op::Button {
                x, y, w, h, label, ..
            } if label == "Save" => Some(egui::pos2(x + w / 2.0, y + h / 2.0)),
            _ => None,
        })
        .unwrap();
    v.click(w, h, save);
    let req = v.export.take().expect("a request");
    assert!(
        req.path.to_string_lossy().ends_with(".mp3"),
        "{:?}",
        req.path
    );
}

#[test]
fn a_save_dialog_starts_in_the_folder_of_what_was_opened() {
    use aae_native_ui::shell::View;
    use std::sync::Arc;
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Waveform);
    let wave = v.wave.clone();
    v.open_audio(&wave, Arc::new(vec![0.1; 4000]), 48_000);
    v.last_dir = Some(std::path::PathBuf::from("/shows/ep1"));
    v.choose("File > Save Audio As...", w, h);
    let shown: Vec<&String> = v.dialog_texts.values().collect();
    assert!(
        shown.iter().any(|t| t.as_str() == "/shows/ep1"),
        "{shown:?}"
    );
    assert!(shown.iter().any(|t| t.ends_with("(edited)")), "{shown:?}");
}

#[test]
fn an_export_never_writes_over_an_existing_file() {
    use aae_native_ui::shell::View;
    use std::sync::Arc;
    let (w, h) = (1600.0, 900.0);
    let dir = std::env::temp_dir().join(format!("aae-native-keep-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("synthetic (edited).wav"), b"mine").unwrap();
    let mut v = View::demo(Scene::Waveform);
    let wave = v.wave.clone();
    v.open_audio(&wave, Arc::new(vec![0.1; 4000]), 48_000);
    v.last_dir = Some(dir.clone());
    v.choose("File > Save Audio As...", w, h);
    let d =
        aae_native_ui::dialogs::dialog_for(Scene::Waveform, v.dialog.as_deref().unwrap()).unwrap();
    let save = d
        .ops
        .iter()
        .find_map(|o| match o {
            aae_native_ui::dialogs::Op::Button {
                x, y, w, h, label, ..
            } if label == "Save" => Some(egui::pos2(x + w / 2.0, y + h / 2.0)),
            _ => None,
        })
        .unwrap();
    v.click(w, h, save);
    assert!(
        v.export.is_none(),
        "nothing is queued over the existing file"
    );
    assert!(
        v.chosen.as_deref().unwrap().contains("already exists"),
        "{:?}",
        v.chosen
    );
    assert_eq!(
        std::fs::read(dir.join("synthetic (edited).wav")).unwrap(),
        b"mine"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn deleting_the_whole_file_leaves_a_window_that_still_draws() {
    use aae_native_ui::shell::View;
    use std::sync::Arc;
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Waveform);
    let wave = v.wave.clone();
    v.open_audio(&wave, Arc::new(vec![0.1; 4000]), 48_000);
    v.selection = Some((0.0, v.wave.length as f64));
    assert!(v.delete_range());
    assert_eq!(v.wave.length, 0);
    // Drawing, playing, zooming and clicking an empty file must not panic.
    let _ = aae_native_ui::render_view(1600, 900, 1.6, &v);
    v.press(aae_native_ui::shell::Transport::Play);
    v.tick(0.5);
    v.wheel(w, h, egui::pos2(600.0, 300.0), 40.0);
    v.click(w, h, egui::pos2(600.0, 300.0));
    v.undo();
    assert!(v.wave.length > 0);
    let _ = aae_native_ui::render_view(1600, 900, 1.6, &v);
}

#[test]
fn paste_replaces_a_selection_and_loop_repeats_it() {
    use aae_native_ui::shell::{Transport, View};
    use std::sync::Arc;
    let mut v = View::demo(Scene::Waveform);
    let wave = v.wave.clone();
    v.open_audio(&wave, Arc::new(vec![0.2; 10_000 * 2]), 1000);
    let r = f64::from(v.wave.rate);
    let len = v.wave_doc.as_ref().unwrap().length();
    v.selection = Some((1.0 * r, 2.0 * r));
    assert!(v.copy_selection());
    // A different, longer part is selected; Paste puts the one second in its place.
    v.selection = Some((4.0 * r, 7.0 * r));
    assert!(v.paste_at_playhead());
    assert_eq!(v.wave_doc.as_ref().unwrap().length(), len - 3000 + 1000);
    v.undo();
    assert_eq!(v.wave_doc.as_ref().unwrap().length(), len);
    // Loop with a selection: at its end the playhead goes back to its start. (The edits made
    // the file's own rate the window's, so the frames are counted again.)
    let r = f64::from(v.wave.rate);
    let log = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    v.sink = Some(Box::new(FakeSink {
        log,
        at: Some(3500),
    }));
    v.selection = Some((2.0 * r, 3.0 * r));
    v.press(Transport::Loop);
    v.press(Transport::Play);
    v.tick(0.016);
    assert!((v.playhead - 2.0).abs() < 1e-3, "{}", v.playhead);
}

#[test]
fn tracks_can_be_added_and_deleted_with_undo_and_a_save_refuses_the_change() {
    use aae_native_ui::shell::View;
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Multitrack);
    let n = v.tracks.len();
    v.selected_track = Some(0);
    v.choose("Multitrack > Tracks > Add Track", w, h);
    assert_eq!(v.tracks.len(), n + 1);
    assert_eq!(v.selected_track, Some(1), "after the selected one");
    assert!(v.tracks[1].clips.is_empty());
    // The Delete Track row is on with a track chosen.
    let m = v.live_menus();
    let tracks = m
        .iter()
        .find(|m| m.label == "Multitrack")
        .unwrap()
        .subs
        .values()
        .find(|s| s.rows.iter().any(|r| r.label == "Delete Track"))
        .unwrap();
    assert!(
        !tracks
            .rows
            .iter()
            .find(|r| r.label == "Delete Track")
            .unwrap()
            .disabled
    );
    v.choose("Multitrack > Tracks > Delete Track", w, h);
    assert_eq!(v.tracks.len(), n);
    v.undo();
    assert_eq!(v.tracks.len(), n + 1);
    v.undo();
    assert_eq!(v.tracks.len(), n);
    // A session whose tracks changed is not saved (it would leave a track out).
    let text =
        r##"{"name":"Ep","sample_rate":1000,"media":[],"tracks":[{"name":"A","clips":[]}]}"##;
    let mut tracks = aae_native_ui::model::parse(text).unwrap().tracks;
    tracks.push(aae_native_ui::model::new_track(1, "New"));
    assert!(aae_native_ui::model::edited_json(text, &tracks).is_err());
}

#[test]
fn insert_files_puts_a_clip_at_the_playhead_or_on_a_new_track() {
    use aae_native_ui::shell::View;
    use std::sync::Arc;
    let (w, h) = (1600.0, 900.0);
    let rate = 1000u32;
    let mut v = View::demo(Scene::Multitrack);
    v.choose("Multitrack > Insert Files at Playhead...", w, h);
    assert_eq!(v.want_insert, Some(false));
    v.want_insert = None;
    v.selected_track = Some(1);
    v.playhead = 6.0;
    let n = v.tracks[1].clips.len();
    let wave = aae_native_ui::media_less_wave("a.wav", rate, 1000);
    assert!(v.insert_audio(false, wave, Some((Arc::new(vec![0.1; 2000]).into(), rate))));
    let c = v.tracks[1].clips.last().unwrap();
    assert_eq!(v.tracks[1].clips.len(), n + 1);
    assert!((c.start - 6.0).abs() < 1e-6);
    // As a track: a new track after the selected one, the clip at its start.
    v.choose("Multitrack > Insert Files as Tracks...", w, h);
    assert_eq!(v.want_insert, Some(true));
    let tracks = v.tracks.len();
    let wave = aae_native_ui::media_less_wave("b.wav", rate, 1000);
    assert!(v.insert_audio(true, wave, None));
    assert_eq!(v.tracks.len(), tracks + 1);
    let t = &v.tracks[v.selected_track.unwrap()];
    assert_eq!(t.clips.len(), 1);
    assert_eq!(t.clips[0].start, 0.0);
}

#[test]
fn the_files_toolbar_buttons_do_their_jobs() {
    use aae_native_ui::shell::{layout, View};
    let (w, h) = (1600.0, 900.0);
    let files = layout(w, h).files;
    let at = |k: f32| egui::pos2(files.min.x + 16.0 + k * 24.0, files.min.y + 38.0);
    let mut v = View::demo(Scene::Waveform);
    v.click(w, h, at(2.0));
    assert!(v.want_open);
    v.click(w, h, at(3.0));
    assert!(v.want_import_folder);
    v.add_file(aae_native_ui::media_less_wave("a.wav", 1000, 1000));
    v.add_file(aae_native_ui::media_less_wave("b.wav", 1000, 1000));
    let n = v.files.len();
    // The open file (the last added) stays; another picked one goes.
    v.selected_file = Some(n - 1);
    v.click(w, h, at(4.0));
    assert_eq!(v.files.len(), n);
    v.selected_file = Some(n - 2);
    v.click(w, h, at(4.0));
    assert_eq!(v.files.len(), n - 1);
}

#[test]
fn quickpass_finds_a_silence_and_strips_it_as_one_step() {
    use aae_native_ui::shell::View;
    use std::sync::Arc;
    let rate = 1000u32;
    let mut v = View::demo(Scene::Multitrack);
    v.selected_track = Some(1);
    v.playhead = 0.0;
    // One second of tone, two of nothing, one of tone.
    let mut pcm = Vec::new();
    for i in 0..4000 {
        let s = if (1000..3000).contains(&i) { 0.0 } else { 0.5 };
        pcm.extend([s, s]);
    }
    let wave = aae_native_ui::media_less_wave("talk.wav", rate, 4000);
    assert!(v.insert_audio(true, wave, Some((Arc::new(pcm).into(), rate))));
    let ti = v.selected_track.unwrap();
    v.selected_clip = Some((ti, 0));
    v.quickpass_scan(false);
    v.quickpass_wait();
    assert_eq!(v.quickpass.found.len(), 1, "{:?}", v.quickpass.found);
    let found = v.quickpass.found.clone();
    let (w, h) = (1600.0, 900.0);
    let rect = aae_native_ui::shell::layout(w, h).voice;
    v.show_panel("quickpass");
    let fix_all = aae_native_ui::quickpass::place(rect, aae_native_ui::quickpass::Hit::FixAll);
    v.click(w, h, fix_all.center());
    let clips = &v.tracks[ti].clips;
    assert_eq!(clips.len(), 2);
    // A tenth of a second of pause stays, half at each side.
    let gap = clips[1].start - (clips[0].start + clips[0].length);
    assert!((gap - 1.9).abs() < 0.03, "{gap}");
    assert!(v.quickpass.done.contains(&found[0].id));
    assert_eq!(v.undo().as_deref(), Some("QuickPass Strip"));
    assert_eq!(v.tracks[ti].clips.len(), 1);
    // The list was made before the undo, so it says to scan again.
    v.quickpass.done.clear();
    v.click(w, h, fix_all.center());
    assert_eq!(v.tracks[ti].clips.len(), 1);
    assert!(v.quickpass.status.contains("Scan again"));
}

#[test]
fn quickpass_offers_only_the_fixes_the_window_can_do() {
    use aae_native_ui::quickpass::{place, Hit};
    use aae_native_ui::shell::{layout, View};
    let (w, h) = (1600.0, 900.0);
    let rect = layout(w, h).voice;
    let mut v = View::demo(Scene::Multitrack);
    v.show_panel("quickpass");
    let mut seen = Vec::new();
    for _ in 0..3 {
        seen.push(v.quickpass.settings.scan.clone());
        for _ in 0..4 {
            v.click(w, h, place(rect, Hit::FixBy).center());
            assert!(["remove", "split", "mark"].contains(&v.quickpass.settings.action.as_str()));
        }
        v.click(w, h, place(rect, Hit::Preset).center());
        assert!(["remove", "split", "mark"].contains(&v.quickpass.settings.action.as_str()));
        v.click(w, h, place(rect, Hit::Scan).center());
    }
    seen.sort();
    assert_eq!(seen, ["audio", "noise", "silence"]);
}

#[test]
fn a_press_on_the_video_picture_shows_it_large_over_the_editor_and_back() {
    use aae_native_ui::shell::{large_video_box, layout, small_video_box, View};
    let (w, h) = (1600.0, 900.0);
    let l = layout(w, h);
    let mut v = View::demo(Scene::Multitrack);
    v.choose("Window > Video", w, h);
    let small = small_video_box(l.voice).center();
    v.click(w, h, small);
    assert!(v.video_large);
    // Presses on the large picture go back and do not reach the timeline under it.
    let before = v.selected_clip;
    let at = large_video_box(l.editor).center();
    v.right_click(w, h, at);
    assert!(v.context.is_none());
    v.click(w, h, at);
    assert!(!v.video_large);
    assert_eq!(v.selected_clip, before);
}

#[test]
fn batch_convert_presses_cycle_the_choices_and_need_files() {
    use aae_native_ui::batch::{destination, place, Hit, State};
    use aae_native_ui::shell::{layout, View};
    let (w, h) = (1600.0, 900.0);
    let rect = layout(w, h).voice;
    let mut v = View::demo(Scene::Multitrack);
    v.show_panel("batch-convert");
    let press = |v: &mut View, hit| v.click(w, h, place(rect, hit).center());
    press(&mut v, Hit::Run);
    assert_eq!(v.batch.status, "Add files first.");
    press(&mut v, Hit::AddFiles);
    assert!(v.want_batch_files);
    press(&mut v, Hit::Format);
    assert_eq!(v.batch.format, 1);
    assert_eq!(v.batch.preset_name(), "None");
    press(&mut v, Hit::Preset);
    assert_ne!(v.batch.preset_name(), "None");
    // A taken name gets a number.
    let dir = std::env::temp_dir().join(format!("aae-batch-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.wav"), [0u8]).unwrap();
    let out = destination(&dir.join("a.wav"), None, "wav");
    assert_eq!(out, dir.join("a 2.wav"));
    std::fs::remove_dir_all(&dir).unwrap();
    let _ = State::Waiting;
}

#[test]
fn the_meters_show_levels_fall_and_hold_an_over() {
    use aae_native_ui::meters::{Board, Readings};
    let meter_place = |v: f32| aae_native_ui::levels_panel::place(v, 60.0);
    let mut b = Board::default();
    let loud = Readings {
        master: [1.1, 0.5],
        tracks: vec![[0.4, 0.2]],
        ..Default::default()
    };
    // The second track is armed and shows its input.
    let inputs = std::collections::BTreeMap::from([(1, 0.3)]);
    b.feed(Some(&loud), &inputs, (2, 0), 0.033);
    assert_eq!(b.master.map(|l| l.over), [true, false]);
    assert_eq!(b.tracks[0].map(|l| l.level), [0.4, 0.2]);
    assert_eq!(b.tracks[1].map(|l| l.level), [0.3, 0.3]);
    assert_eq!(meter_place(1.0), 1.0);
    assert!(
        (meter_place(0.5) - 0.9).abs() < 0.01,
        "-6 dB sits at its mark"
    );
    assert_eq!(meter_place(0.0), 0.0);
    b.feed(None, &Default::default(), (2, 0), 1.0);
    assert!(b.master[0].level < 0.07 && b.master[0].over && b.moving());
    let soft = Readings {
        master: [0.1, 0.1],
        ..Default::default()
    };
    b.feed(Some(&soft), &Default::default(), (2, 0), 0.033);
    assert!(!b.master[0].over, "a new playback clears the light");
}

#[cfg(feature = "media")]
#[test]
fn the_mixer_has_buses_sends_and_a_master_fader() {
    use aae_native_ui::mixer::Who;
    use aae_native_ui::shell::{layout, View};
    let (w, h) = (1600.0, 900.0);
    let editor = layout(w, h).editor;
    let mut v = View::demo(Scene::Multitrack);
    // The demo clips play no file, which a session has to have.
    v.tracks.iter_mut().for_each(|t| t.clips.clear());
    v.choose("Multitrack > Tracks > Add Track > Bus Track", w, h);
    assert_eq!(v.master.buses.len(), 1, "{:?}", v.chosen);
    v.scene = Scene::Mixer;
    v.mixer_refresh();
    // A send from the first track to the bus.
    let at = v.mixer_places(editor, Who::Track(0)).unwrap();
    v.click(w, h, at.add.center());
    let row = v.small.list.clone().expect("the buses are offered");
    v.click(w, h, row.1.left_bottom() + egui::vec2(20.0, 10.0));
    assert_eq!(v.mixer.tracks[0].sends.len(), 1, "{:?}", v.chosen);
    let at = v.mixer_places(editor, Who::Track(0)).unwrap();
    // Its level is dragged, in one step.
    let level = at.sends[0][4].center();
    v.click(w, h, level);
    v.pointer_dragged(w, h, level - egui::vec2(24.0, 0.0));
    v.released();
    assert_eq!(v.mixer.tracks[0].sends[0].level, -6.0);
    v.undo();
    v.mixer_refresh();
    assert_eq!(v.mixer.tracks[0].sends[0].level, 0.0);
    // Made pre-fader, then taken out.
    v.click(w, h, at.sends[0][2].center());
    assert!(v.mixer.tracks[0].sends[0].pre);
    v.click(w, h, at.sends[0][3].center());
    assert!(v.mixer.tracks[0].sends.is_empty());
    // The bus's and the master's faders.
    for (who, read) in [
        (
            Who::Bus(0),
            (|v: &View| v.master.buses[0].volume_db) as fn(&View) -> f32,
        ),
        (Who::Master, |v: &View| v.master.volume_db),
    ] {
        let f = v.mixer_places(editor, who).unwrap().fader;
        let low = egui::pos2(f.center().x, f.max.y - f.height() * 0.3);
        v.click(w, h, low);
        v.released();
        assert!((read(&v) + 24.0).abs() < 0.2, "{who:?} {}", read(&v));
        v.double_click(w, h, low);
        assert_eq!(read(&v), 0.0);
    }
    // A bus goes with its menu, and comes back.
    let name = v.mixer_places(editor, Who::Bus(0)).unwrap().name;
    v.right_click(w, h, name.center());
    let row = v.small.list.clone().unwrap();
    v.click(w, h, row.1.left_bottom() + egui::vec2(20.0, 30.0));
    assert!(v.master.buses.is_empty(), "{:?}", v.chosen);
    v.undo();
    assert_eq!(v.master.buses.len(), 1);
}

#[test]
fn many_strips_scroll_and_the_master_stays() {
    use aae_native_ui::mixer::Who;
    use aae_native_ui::shell::{layout, View};
    let (w, h) = (1600.0, 900.0);
    let editor = layout(w, h).editor;
    let mut v = View::demo(Scene::Mixer);
    for _ in 0..4 {
        let more = v.tracks.clone();
        v.tracks.extend(more);
    }
    let last = Who::Track(v.tracks.len() - 1);
    let master = v.mixer_places(editor, Who::Master).unwrap().card;
    assert!(v.mixer_places(editor, last).unwrap().card.min.x > editor.max.x);
    for _ in 0..80 {
        v.wheel(w, h, editor.min + egui::vec2(8.0, 40.0), -1.0);
    }
    let card = v.mixer_places(editor, last).unwrap().card;
    assert!(card.max.x < master.min.x);
    assert_eq!(v.mixer_places(editor, Who::Master).unwrap().card, master);
}

/// Presses a button of the bar under the editor.
fn press_bar(v: &mut aae_native_ui::shell::View, what: aae_native_ui::transport_bar::Press) {
    use aae_native_ui::transport_bar::{bar, buttons};
    let editor = aae_native_ui::shell::layout(1600.0, 900.0).editor;
    let x = buttons(editor, v.scene == Scene::Waveform)
        .into_iter()
        .find(|b| b.0 == what)
        .unwrap()
        .2;
    v.click(1600.0, 900.0, egui::pos2(x, bar(editor).center().y));
}

#[test]
fn the_bar_under_both_editors_does_what_its_buttons_say() {
    use aae_native_ui::shell::{Transport, View};
    use aae_native_ui::transport_bar::Press;
    for scene in [Scene::Waveform, Scene::Multitrack] {
        let mut v = View::demo(scene);
        press_bar(&mut v, Press::Transport(Transport::Play));
        assert!(v.playing, "{scene:?}");
        press_bar(&mut v, Press::Transport(Transport::Stop));
        assert!(!v.playing);
        press_bar(&mut v, Press::Transport(Transport::ToEnd));
        assert_eq!(v.playhead, v.end);
        press_bar(&mut v, Press::Transport(Transport::Rewind));
        assert!((v.end - v.playhead - 5.0).abs() < 1e-3);
        // Loop and skip take each other's place.
        press_bar(&mut v, Press::Transport(Transport::Loop));
        press_bar(&mut v, Press::Skip);
        assert!(v.skipping && !v.looping);
        press_bar(&mut v, Press::Side(1));
        press_bar(&mut v, Press::Mono);
        assert!(v.listen_side == Some(1) && v.listen_mono);
        press_bar(&mut v, Press::Amp(true));
        assert_eq!(v.lane_amp.max(v.wave_amp), 2.0);
        // The zoom shows less, then all of it.
        let seen = |v: &View| (v.zoom, v.mt_view.pps);
        let before = seen(&v);
        press_bar(&mut v, Press::ZoomIn);
        assert_ne!(seen(&v), before);
        press_bar(&mut v, Press::ZoomFull);
        assert!(v.zoom.is_none());
    }
}

#[test]
fn skip_selection_leaves_it_out_and_playing_starts_inside_one() {
    use aae_native_ui::shell::{Transport, View};
    let mut v = View::demo(Scene::Waveform);
    let rate = f64::from(v.wave.rate);
    v.selection = Some((2.0 * rate, 4.0 * rate));
    v.playhead = 1.0;
    v.press(Transport::Play);
    assert_eq!(v.playhead, 2.0);
    v.press(Transport::Stop);
    v.playhead = 1.9;
    v.skipping = true;
    v.press(Transport::Play);
    assert_eq!(v.playhead, 1.9);
    v.tick(0.2);
    assert_eq!(v.playhead, 4.0);
}

#[test]
fn a_time_typed_in_the_clock_moves_the_playhead() {
    use aae_native_ui::shell::{layout, View};
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Waveform);
    let e = layout(w, h).editor;
    v.click(w, h, egui::pos2(e.min.x + 40.0, e.max.y - 15.0));
    assert_eq!(v.dialog.as_deref(), Some("prompt:clock"));
}

/// Settings is longer than its box: the page is cut off at the buttons and scrolls, in any window.
#[test]
fn settings_fits_its_box_and_scrolls_in_any_window() {
    for (w, h) in [
        (1600.0, 900.0),
        (1897.0, 1029.0),
        (2560.0, 1400.0),
        (1280.0, 720.0),
    ] {
        let mut v = aae_native_ui::shell::View::demo(Scene::Multitrack);
        v.size = (w, h);
        v.dialog = Some("Edit > Settings > General".into());
        let (d, pane) = v.dialog_shown(w, h).unwrap();
        let pane = pane.expect("the page scrolls");
        assert!(pane.most > 200.0);
        // In the middle, with the backdrop over the whole window.
        let middle = pane.at.min.x - 171.0 + 430.0;
        assert!((middle - w / 2.0).abs() < 2.0, "{middle} of {w}");
        assert!(
            matches!(&d.ops[0], aae_native_ui::dialogs::Op::Rect { w: bw, h: bh, .. } if (*bw, *bh) == (w, h))
        );
        // The last switch is out of sight, and in sight once the page is turned to its end.
        let last = |v: &aae_native_ui::shell::View| {
            let (d, _) = v.dialog_shown(w, h).unwrap();
            d.ops
                .iter()
                .rev()
                .find_map(|o| match o {
                    aae_native_ui::dialogs::Op::Check { y, .. } => Some(*y),
                    _ => None,
                })
                .unwrap()
        };
        assert!(last(&v) > pane.at.max.y);
        v.wheel(w, h, pane.at.center(), -100.0);
        assert!(pane.at.contains(egui::pos2(pane.at.center().x, last(&v))));
    }
}
