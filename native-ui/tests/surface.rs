// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Hardware controllers: what a fader box sends does what the mouse does, and Edit > Controllers
//! says what each of its controls is for.
#![cfg(feature = "media")]

use aae_native_ui::shell::{Scene, View};
use aae_native_ui::surface::{Say, PATH};
use serde_json::{json, Value};

const W: f32 = 1600.0;
const H: f32 = 900.0;

struct Folder(std::path::PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn view(name: &str) -> (View, Folder) {
    let dir = std::env::temp_dir().join(format!("aae-surface-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.settings_dir = Some(dir.clone());
    v.clear_session();
    for _ in 0..3 {
        v.choose("Multitrack > Tracks > Add Mono Audio Track", W, H);
    }
    while v.tracks.len() < 3 {
        v.add_track();
    }
    v.surface_tick();
    (v, Folder(dir))
}

fn send(v: &mut View, kind: &str, channel: u8, number: u8, value: u16) {
    v.surface_heard(&[json!({
        "port": "Desk", "kind": kind, "channel": channel, "number": number, "value": value,
    })]);
}

fn press(v: &mut View, label: &str) {
    let p = v.modal_placed(W, H).unwrap();
    let all = p.body.buttons().into_iter().chain(p.feet.buttons());
    let (_, _, b) = all
        .into_iter()
        .find(|b| b.0 == label)
        .unwrap_or_else(|| panic!("no {label}"));
    v.click(W, H, b.center());
}

fn last(v: &View) -> Option<String> {
    v.history.snapshot().undo_label
}

#[test]
fn a_surface_runs_the_faders_buttons_and_transport() {
    let (mut v, _dir) = view("runs");
    v.choose(PATH, W, H);
    assert_eq!(v.surface.say.last(), Some(&Say::Look));
    v.surface.found = Some(vec!["Desk".into(), "Keys".into()]);
    press(&mut v, "Use Mackie Control Layout");
    v.modal_act("port:0");
    assert!(v.surface.say.contains(&Say::Open(vec!["Desk".into()])));
    if let Ok(to) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, &v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(std::path::Path::new(&to).join("controllers.png"), png).unwrap();
    }
    press(&mut v, "Done");
    assert!(v.modal.is_none());

    // A fader's moves are one step.
    for value in [4000, 6000, 8000] {
        send(&mut v, "bend", 1, 0, value);
    }
    let level = v.tracks[1].volume_db;
    assert!(level < -1.0, "{level}");
    assert_eq!(last(&v).as_deref(), Some("Track Volume"));
    v.undo();
    assert_eq!(v.tracks[1].volume_db, 0.0);
    // An endless knob turns the pan by how far it went.
    send(&mut v, "cc", 0, 16, 5);
    assert_eq!(v.tracks[0].pan, 10.0);
    // Mute, solo and arm, once for a press and not again when it is let go.
    for (number, value) in [(18, 127), (18, 0), (8, 127), (0, 127)] {
        send(&mut v, "note", 0, number, value);
    }
    assert!(v.tracks[2].muted && v.tracks[0].solo && v.tracks[0].armed);
    send(&mut v, "bend", 8, 0, 3000);
    assert!(v.master.volume_db < 0.0);
    // The bank moves the surface along the tracks.
    send(&mut v, "note", 0, 49, 127);
    send(&mut v, "note", 0, 16, 127);
    assert!(v.tracks[1].muted);
    // The transport.
    v.playhead = 5.0;
    send(&mut v, "note", 0, 91, 127);
    assert_eq!(v.playhead, 0.0);
    // Every command a control can run is one of the menus'.
    for (id, _) in aae_native_ui::controller_map::ACTIONS {
        assert!(
            aae_native_ui::shortcuts::path_of(id).contains(" > "),
            "{id}"
        );
    }
}

#[test]
fn a_control_is_learned_and_feedback_follows_the_screen() {
    let (mut v, _dir) = view("learns");
    v.choose(PATH, W, H);
    v.modal_act("target:2");
    v.modal_act("relative");
    press(&mut v, "Learn");
    assert!(v
        .modal_placed(W, H)
        .unwrap()
        .body
        .words()
        .iter()
        .any(|t| t.contains("Move or press")));
    send(&mut v, "cc", 3, 20, 65);
    // Learning takes the control and does nothing else with it.
    assert_eq!(v.tracks[0].pan, 0.0);
    let words = v.modal_placed(W, H).unwrap().body.words().join("|");
    assert!(words.contains("Knob 20, channel 4"), "{words}");
    assert!(words.contains("Track 1 Pan (turns)"), "{words}");
    assert!(words.contains("1 control set"), "{words}");
    send(&mut v, "cc", 3, 20, 65);
    assert_eq!(v.tracks[0].pan, -2.0);

    // Both interfaces keep it in the same place.
    let kept =
        aae_native_ui::session::preferences::load_preferences(v.settings_dir.as_deref().unwrap());
    let one: &Value = &kept["app.settings"]["controllerBindings"][0];
    assert_eq!(one["target"], json!({"type": "pan", "track": 0}));
    assert_eq!(one["relative"], true);

    v.modal_act("mackie:");
    v.surface.found = Some(vec!["Desk".into()]);
    v.modal_act("port:0");
    v.surface.say.clear();
    v.modal_act("feedback:");
    let sent = |v: &View| {
        let all = v.surface.say.iter().filter_map(|s| match s {
            Say::Send(port, m) if port == "Desk" => Some(m.clone()),
            _ => None,
        });
        all.flatten().collect::<Vec<_>>()
    };
    assert!(sent(&v).len() > 20, "everything is shown at first");
    v.surface_tick();
    v.surface.say.clear();
    // A track muted with the mouse lights its button; nothing else is sent again.
    v.press_toggle(1, 0);
    v.surface_tick();
    assert_eq!(sent(&v), vec![vec![0x90, 17, 127]]);
    v.modal_act("clear:");
    v.close_modal();
}
