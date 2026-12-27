// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Settings > Audio Devices and Settings > Channel Routing.
#![cfg(feature = "media")]

use aae_native_ui::audio_page::{Ask, Details, Found};
use aae_native_ui::shell::{Scene, View};
use egui::Pos2;
use serde_json::{json, Value};

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn found(asio: bool) -> Found {
    Found {
        asio,
        outputs: match asio {
            true => vec!["Test Driver".into()],
            false => vec!["Speakers".into(), "Headphones".into()],
        },
        default_output: (!asio).then(|| "Speakers".into()),
        inputs: match asio {
            true => vec![("Test Driver".into(), 4)],
            false => vec![("Microphone".into(), 2)],
        },
        asio_built: true,
        drivers: vec!["Test Driver".into(), "Other Driver".into()],
    }
}

const ASK: Ask = Ask {
    found,
    details: |name| {
        Ok(Details {
            driver: name.into(),
            name: name.into(),
            inputs: vec!["Host Mic".into(), "Guest Mic".into()],
            outputs: vec!["Out L".into(), "Out R".into()],
            rates: vec![44_100, 48_000],
            rate: Some(48_000),
            buffer: Some((64, 2048, 256)),
            latency: Some((256, 256)),
        })
    },
    set_rate: |_, rate| Ok(rate),
    panel: |_| Ok(()),
    channels: || 4,
};

fn view(page: &str) -> (View, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("aae-audio-{page}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.settings_dir = Some(dir.clone());
    v.ask_audio = Some(ASK);
    v.choose(&format!("Edit > Settings > {page}"), W, H);
    v.wait_pages();
    (v, dir)
}

/// Presses a button of the dialog around the page.
fn button(v: &mut View, label: &str) {
    let (d, _) = v.dialog_shown(W, H).unwrap();
    let at = d.ops.iter().find_map(|o| match o {
        aae_native_ui::dialogs::Op::Button {
            x,
            y,
            w,
            h,
            label: l,
            ..
        } if l == label && *y < 5000.0 => Some(Pos2::new(x + w / 2.0, y + h / 2.0)),
        _ => None,
    });
    v.click(W, H, at.unwrap_or_else(|| panic!("no button {label}")));
}

/// Presses the thing on the page that asks for `act`, turning the wheel until it shows.
fn press(v: &mut View, act: &str) {
    for _ in 0..60 {
        let (form, a) = v.live_page(W, H).unwrap();
        let mut y = a.min.y + 1.0;
        while y < a.max.y {
            let mut x = a.min.x + 1.0;
            while x < a.max.x {
                let at = Pos2::new(x, y);
                if form.hit(at).as_deref() == Some(act) {
                    v.click(W, H, at);
                    v.wait_pages();
                    return;
                }
                x += 6.0;
            }
            y += 5.0;
        }
        v.wheel(W, H, a.center(), -3.0);
    }
    panic!("nothing asks for {act}");
}

/// Picks the line `label` of the open list.
fn pick(v: &mut View, label: &str) {
    let (_, from, rows) = v.small.list.clone().expect("a list");
    let n = rows.iter().position(|r| r.0.trim() == label);
    let n = n.unwrap_or_else(|| panic!("{label} is not in {rows:?}"));
    let b = aae_native_ui::small_panels::list_box(from, rows.len(), H);
    let y = b.min.y + 2.0 + (n as f32 + 0.5) * aae_native_ui::small_panels::ROW;
    v.click(W, H, egui::pos2(b.center().x, y));
    v.released();
    v.wait_pages();
}

fn app(dir: &std::path::Path) -> Value {
    let all = aae_native_ui::session::preferences::load_preferences(dir);
    all["app.settings"].clone()
}

fn words(v: &View) -> String {
    let (form, _) = v.live_page(W, H).unwrap();
    form.words().join(" ")
}

fn ok(v: &mut View) {
    button(v, "OK");
}

#[test]
fn the_driver_is_changed_and_asked() {
    let (mut v, dir) = view("Audio Devices");
    press(&mut v, "list:out");
    pick(&mut v, "Headphones");
    press(&mut v, "list:in");
    pick(&mut v, "Stereo, channels 1-2");
    press(&mut v, "list:driver");
    pick(&mut v, "ASIO");
    // The names of the other driver's devices mean nothing here.
    press(&mut v, "list:out");
    pick(&mut v, "Test Driver");
    press(&mut v, "audio:read");
    let said = words(&v);
    assert!(said.contains("2 in, 2 out"), "{said}");
    press(&mut v, "audio:rate:44100");
    assert!(words(&v).contains("44,100 Hz"));
    // A channel has the name the driver gives it.
    press(&mut v, "list:in");
    pick(&mut v, "Mono, Guest Mic");
    press(&mut v, "list:buffer");
    pick(&mut v, "256 frames (5.3 ms at 48 kHz)");
    let _ = aae_native_ui::render_view(1600, 900, 1.0, &v);
    ok(&mut v);
    let app = app(&dir);
    assert_eq!(app["driver"], "asio");
    assert_eq!(app["output"], "Test Driver");
    assert_eq!(app["waveInput"], "Mono: Test Driver 2");
    assert_eq!(app["bufferFrames"], 256);
}

#[test]
fn no_driver_is_read_while_sound_plays() {
    let (mut v, _) = view("Audio Devices");
    press(&mut v, "list:driver");
    pick(&mut v, "ASIO");
    v.playing = true;
    press(&mut v, "audio:read");
    assert!(words(&v).contains("Stop playback and recording first"));
}

#[test]
fn mono_speakers_and_reset() {
    let (mut v, dir) = view("Channel Routing");
    assert!(words(&v).contains("It has 4 outputs"));
    press(&mut v, "list:pair:0");
    pick(&mut v, "Output 3");
    press(&mut v, "audio:mono");
    press(&mut v, "list:spk:LFE");
    pick(&mut v, "Output 4");
    ok(&mut v);
    assert_eq!(app(&dir)["outputPair"], json!([2, 2]));
    assert_eq!(app(&dir)["speakerOutputs"], json!({"LFE": 3}));
    v.choose("Edit > Settings > Channel Routing", W, H);
    press(&mut v, "audio:mono");
    press(&mut v, "audio:unroute");
    ok(&mut v);
    assert_eq!(app(&dir)["outputPair"], json!([0, 1]));
    assert_eq!(app(&dir)["speakerOutputs"], json!({}));
}
