// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The window of a Voice Chain effect: its dials, numbers, switches and lists, its graphs, its
//! presets, and that each change is one undo step.
#![cfg(feature = "media")]

use std::path::PathBuf;

use aae_native_ui::fx_window::{Act, Grip, Page};
use aae_native_ui::multitrack::Slot;
use aae_native_ui::shell::{Scene, View};
use egui::{pos2, vec2, Pos2, Rect};

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// A session of one track with `effect` on it, and its window open.
fn view(effect: &str) -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.clear_session();
    v.choose("View > Multitrack Editor", W, H);
    if v.tracks.is_empty() {
        v.add_track();
    }
    v.tracks[0].name = "Host".into();
    let slot = Slot {
        effect: format!("altaudio.{effect}"),
        ..Default::default()
    };
    let id = slot.id;
    v.tracks[0].chain = vec![slot];
    v.selected_track = Some(0);
    v.open_fx(id);
    settle(&mut v);
    v
}

fn settle(v: &mut View) {
    for _ in 0..400 {
        v.tick(0.0);
        std::thread::sleep(std::time::Duration::from_millis(3));
        let f = v.fx.as_ref().unwrap();
        if !f.graph.busy() {
            return;
        }
    }
}

fn page(v: &View) -> Page {
    v.fx_page(W, H, None).expect("the window is open")
}

fn place(v: &View, want: impl Fn(&Act) -> bool) -> Rect {
    let g = page(v);
    let found = g.hits.iter().rev().find(|h| want(&h.1));
    found.unwrap_or_else(|| panic!("not in the window")).0
}

fn key(want: &'static str) -> impl Fn(&Act) -> bool {
    move |a| matches!(a, Act::Dial(k) if k == want)
}

fn drag(v: &mut View, from: Pos2, to: Pos2) {
    v.click(W, H, from);
    v.pointer_dragged(W, H, from.lerp(to, 0.5));
    v.pointer_dragged(W, H, to);
    v.released();
}

fn press(v: &mut View, at: Pos2) {
    v.click(W, H, at);
    v.released();
}

fn value(v: &View, key: &str) -> f64 {
    v.tracks[0].chain[0].params[key]
}

/// The name of the last step.
fn last(v: &View) -> Option<String> {
    v.history.snapshot().undo_label
}

fn undo(v: &mut View) {
    v.choose("Edit > Undo", W, H);
}

fn shot(v: &View, name: &str) {
    if let Ok(to) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(PathBuf::from(&to).join(format!("fx-{name}.png")), png).unwrap();
    }
}

#[test]
fn a_dial_a_number_a_switch_and_a_list_each_make_one_step() {
    let mut v = view("limiter");
    shot(&v, "limiter");
    let at = place(&v, key("ceiling")).center();
    drag(&mut v, at, at + vec2(0.0, 40.0));
    let low = value(&v, "ceiling");
    assert!(low < -6.0, "{low}");
    assert_eq!(last(&v).as_deref(), Some("Limiter Ceiling"));
    // Twice on a dial is back to its default.
    v.click(W, H, at);
    v.released();
    v.double_click(W, H, at);
    assert_eq!(value(&v, "ceiling"), -6.0);
    undo(&mut v);
    assert_eq!(value(&v, "ceiling"), low);
    undo(&mut v);
    assert!(!v.tracks[0].chain[0].params.contains_key("ceiling"));

    // A press on the number types one; its unit and "k" are understood.
    let at = place(&v, |a| matches!(a, Act::Field(k) if k == "ceiling")).center();
    press(&mut v, at);
    v.type_text("-3.5 dB");
    let title = page(&v).win.min + vec2(60.0, 10.0);
    press(&mut v, title);
    assert_eq!(value(&v, "ceiling"), -3.5);
    // The wheel over it is one step once it rests.
    v.wheel(W, H, at, 1.0);
    v.wheel(W, H, at, 1.0);
    std::thread::sleep(std::time::Duration::from_millis(400));
    v.tick(0.0);
    assert!(value(&v, "ceiling") > -3.5);
    undo(&mut v);
    assert_eq!(value(&v, "ceiling"), -3.5);

    let at = place(&v, |a| matches!(a, Act::Flip(_))).center();
    press(&mut v, at);
    let p = &v.tracks[0].chain[0].params;
    assert!(p.values().any(|x| *x == 1.0) || p.values().any(|x| *x == 0.0));

    let mut v = view("hum_cut");
    shot(&v, "hum");
    let at = place(&v, |a| matches!(a, Act::List(_))).center();
    press(&mut v, at);
    let (_, from, rows) = v.small.list.clone().unwrap();
    assert!(rows.len() > 1, "{rows:?}");
    let b = aae_native_ui::small_panels::list_box(from, rows.len(), H);
    let last = pos2(b.center().x, b.max.y - b.height() / rows.len() as f32 / 2.0);
    press(&mut v, last);
    assert_eq!(v.tracks[0].chain[0].params.len(), 1);
}

#[test]
fn the_window_moves_and_closes_and_lets_the_rest_be_used() {
    let mut v = view("limiter");
    let was = page(&v).win;
    let bar = was.min + vec2(80.0, 12.0);
    drag(&mut v, bar, bar + vec2(-300.0, -200.0));
    let now = page(&v).win;
    assert!((now.min - was.min - vec2(-300.0, -200.0)).length() < 1.0);
    // A press elsewhere does what it always does.
    v.choose("Multitrack > Tracks > Add Track > Mono Audio Track", W, H);
    assert!(v.fx.is_some());
    let close = place(&v, |a| matches!(a, Act::Do(d) if d == "close"));
    press(&mut v, close.center());
    assert!(v.fx.is_none());
    // The power button bypasses the effect.
    let mut v = view("limiter");
    let on = place(&v, |a| matches!(a, Act::Do(d) if d == "power"));
    press(&mut v, on.center());
    assert!(!v.tracks[0].chain[0].enabled);
    // An effect taken out of the chain takes its window along.
    v.set_chain(0, Vec::new());
    v.tick(0.0);
    assert!(v.fx.is_none());
}

#[test]
fn the_eq_is_set_on_its_graph() {
    let mut v = view("parametric_eq");
    shot(&v, "eq");
    let grip = |g: Grip| move |a: &Act| matches!(a, Act::Graph(x, _) if *x == g);
    // The third band is Band 1.
    let at = place(&v, grip(Grip::Node(2))).center();
    drag(&mut v, at, at + vec2(100.0, -51.0));
    let p = &v.tracks[0].chain[0].params;
    let (f, g) = p
        .iter()
        .fold((0.0, 0.0), |(f, g), (k, x)| match k.as_str() {
            k if k.ends_with("freq") => (*x, g),
            _ => (f, *x),
        });
    assert!(f > 500.0 && (11.0..13.0).contains(&g), "{p:?}");
    assert_eq!(last(&v).as_deref(), Some("Band 1 Point"));
    settle(&mut v);
    let curve = &v.fx.as_ref().unwrap().graph.curve;
    let top = curve.iter().map(|c| c.1).fold(f64::MIN, f64::max);
    assert!((top - g).abs() < 0.3, "{top}");
    shot(&v, "eq-set");
    // Its width, and the wheel over it.
    let edge = place(&v, grip(Grip::Wide(2))).center();
    drag(&mut v, edge, edge + vec2(40.0, 0.0));
    assert_eq!(last(&v).as_deref(), Some("Band 1 Width"));
    // Twice on the high-pass turns it on.
    let hp = place(&v, grip(Grip::Node(0))).center();
    v.double_click(W, H, hp);
    assert_eq!(value(&v, "hp_on"), 1.0);
    undo(&mut v);
    undo(&mut v);
    undo(&mut v);
    assert!(v.tracks[0].chain[0].params.is_empty());
}

#[test]
fn points_are_added_to_a_curve_and_taken_away() {
    for (effect, add, gone) in [
        ("dynamics_curve", "Add Curve Point", "Remove Curve Point"),
        ("phase_curve", "Add Phase Point", "Remove Phase Point"),
    ] {
        let mut v = view(effect);
        shot(&v, effect);
        let plot = place(&v, |a| matches!(a, Act::Graph(Grip::Ground, _)));
        let at = plot.min + plot.size() * vec2(0.6, 0.2);
        press(&mut v, at);
        assert_eq!(last(&v).as_deref(), Some(add));
        assert_eq!(value(&v, "points"), 3.0);
        v.right_click(W, H, at);
        assert_eq!(last(&v).as_deref(), Some(gone));
        assert_eq!(value(&v, "points"), 2.0);
        assert!(v.context.is_none());
    }
}

#[test]
fn faces_of_their_own() {
    let mut v = view("dynamics");
    shot(&v, "dynamics");
    let at = place(&v, |a| matches!(a, Act::Graph(Grip::Threshold, _))).center();
    drag(&mut v, at, at + vec2(-50.0, 0.0));
    assert_eq!(last(&v).as_deref(), Some("Dynamics Threshold"));
    let at = place(&v, |a| matches!(a, Act::Slide(k, ..) if k == "attack"));
    let end = pos2(at.max.x - 7.0, at.center().y);
    drag(&mut v, at.center(), end);
    assert_eq!(last(&v).as_deref(), Some("Dynamics Attack"));
    let v = view("speech_leveler");
    shot(&v, "leveler");
    let mut v = view("noise_print");
    shot(&v, "noise");
    assert!(v.fx_page(W, H, None).is_some());
    v.close_fx();
}

#[test]
fn presets_are_picked_saved_and_deleted() {
    let dir = std::env::temp_dir().join(format!("aae-fx-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = view("limiter");
    v.settings_dir = Some(dir.clone());
    let id = v.tracks[0].chain[0].id;
    v.open_fx(id);
    let act = |what: &'static str| move |a: &Act| matches!(a, Act::Do(d) if d == what);
    let at = place(&v, act("presets")).center();
    press(&mut v, at);
    let (_, from, rows) = v.small.list.clone().unwrap();
    let first = rows[0].clone();
    let b = aae_native_ui::small_panels::list_box(from, rows.len(), H);
    press(&mut v, pos2(b.center().x, b.min.y + 8.0));
    assert_eq!(v.tracks[0].chain[0].preset.as_deref(), Some(&*first.0));
    // Turning anything makes it no longer that preset.
    let at = place(&v, key("ceiling")).center();
    drag(&mut v, at, at + vec2(0.0, 30.0));
    assert_eq!(v.tracks[0].chain[0].preset, None);

    let at = place(&v, act("save")).center();
    press(&mut v, at);
    assert!(v.dialog.is_some());
    v.type_text("Mine");
    let (d, _) = v.dialog_shown(W, H).unwrap();
    let ok = d.ops.iter().find_map(|o| match o {
        aae_native_ui::dialogs::Op::Button {
            x, y, w, h, label, ..
        } if label == "Save" => Some(pos2(x + w / 2.0, y + h / 2.0)),
        _ => None,
    });
    press(&mut v, ok.unwrap());
    let name = v.tracks[0].chain[0].preset.clone().unwrap();
    assert!(name.ends_with("Mine"), "{name}");
    let kept = aae_native_ui::session::preferences::load_preferences(&dir);
    let all = &kept["voiceChain.effectPresets"]["altaudio.limiter"];
    assert_eq!(all[0]["name"], name);
    let at = place(&v, act("delete-list")).center();
    press(&mut v, at);
    let (_, from, rows) = v.small.list.clone().unwrap();
    assert_eq!(rows[0].0, format!("Delete \"{name}\""));
    let b = aae_native_ui::small_panels::list_box(from, 1, H);
    press(&mut v, b.center());
    let kept = aae_native_ui::session::preferences::load_preferences(&dir);
    assert!(kept["voiceChain.effectPresets"]
        .as_object()
        .unwrap()
        .is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_effects_menu_adds_to_the_chain_and_opens_the_window() {
    let mut v = view("limiter");
    v.close_fx();
    v.choose("Effects > Dynamics > Dynamics", W, H);
    assert_eq!(v.tracks[0].chain.len(), 2);
    assert!(v.fx.is_some());
    assert_eq!(v.tracks[0].chain[1].effect, "altaudio.dynamics");
}

/// Waits for a file that is being read.
fn read(v: &mut View) {
    for _ in 0..400 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        v.tick(0.0);
        if !v.fx.as_ref().unwrap().extra.busy {
            break;
        }
    }
    settle(v);
}

/// A second of a dying click, as a room's echo.
fn echo(dir: &std::path::Path) -> PathBuf {
    let path = dir.join("Small Room.wav");
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(&path, spec).unwrap();
    for n in 0..44_100 {
        let t = n as f32 / 44_100.0;
        let x = (n as f32 * 1.7).sin() * (-t * 6.0).exp() * 0.8;
        for _ in 0..2 {
            w.write_sample((x * 32_000.0) as i16).unwrap();
        }
    }
    w.finalize().unwrap();
    path
}

#[test]
fn the_reverb_loads_a_response_and_shows_it() {
    use aae_native_ui::fx_files::Kind;
    let dir = std::env::temp_dir().join(format!("aae-ir-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = view("convolution_reverb");
    shot(&v, "reverb");
    let at = place(&v, |a| matches!(a, Act::Do(d) if d == "load:impulse"));
    press(&mut v, at.center());
    let want = v.pages.want.take().expect("a file is asked for");
    v.page_picked(want, &echo(&dir));
    read(&mut v);
    let label = last(&v).unwrap();
    assert_eq!(label, "Load Impulse Response: Small Room");
    assert!(v.tracks[0].chain[0].data.is_some());
    let f = v.fx.as_ref().unwrap();
    assert!((f.extra.ir.as_ref().unwrap().seconds - 1.0).abs() < 0.01);
    // Its level is set on a fader that stands up.
    let wet = place(&v, |a| matches!(a, Act::Slide(k, _, true) if k == "wet"));
    let (from, to) = (wet.center(), pos2(wet.center().x, wet.min.y + 7.0));
    drag(&mut v, from, to);
    assert_eq!(value(&v, "wet"), 6.0);
    let at = place(&v, key("length")).center();
    drag(&mut v, at, at + vec2(0.0, 90.0));
    let at = place(&v, key("predelay")).center();
    drag(&mut v, at, at - vec2(0.0, 90.0));
    shot(&v, "reverb-set");
    let at = place(&v, |a| matches!(a, Act::Do(d) if d == "clear:impulse"));
    press(&mut v, at.center());
    assert_eq!(last(&v).as_deref(), Some("Clear Impulse Response"));
    assert!(v.tracks[0].chain[0].data.is_none());
    // A file that is no sound says so, and changes nothing.
    let bad = dir.join("note.wav");
    std::fs::write(&bad, b"not a sound").unwrap();
    v.fx_load(Kind::Impulse, &bad);
    read(&mut v);
    let f = v.fx.as_ref().unwrap();
    assert!(f.extra.failed.as_ref().unwrap().contains("did not load"));
    assert!(v.tracks[0].chain[0].data.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_amp_takes_a_cabinet_and_says_what_a_capture_is() {
    use aae_native_ui::fx_files::{amp_of, Kind};
    let dir = std::env::temp_dir().join(format!("aae-cab-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = view("amp_model");
    shot(&v, "amp");
    v.fx_load(Kind::Cabinet, &echo(&dir));
    read(&mut v);
    assert_eq!(last(&v).as_deref(), Some("Load Cabinet"));
    let f = v.fx.as_ref().unwrap();
    let cabinet = f.extra.amp.cabinet.clone().unwrap();
    assert_eq!(cabinet, ("Small Room".to_string(), 1000, 44_100.0));
    shot(&v, "amp-set");
    let at = place(&v, |a| matches!(a, Act::Flip(k) if k == "cab"));
    press(&mut v, at.center());
    assert_eq!(value(&v, "cab"), 0.0);
    let at = place(&v, |a| matches!(a, Act::Do(d) if d == "clear:cabinet"));
    press(&mut v, at.center());
    assert!(v.tracks[0].chain[0].data.is_none());
    let _ = std::fs::remove_dir_all(&dir);

    let a = amp_of(Some(
        r#"{"model":{"architecture":"ConvNet","sample_rate":48000,"metadata":{"gear_make":"Acme","gear_model":"Ten"}},"model_name":"Lead"}"#,
    ));
    let m = a.model.unwrap();
    assert_eq!((m.name.as_str(), m.gear.as_str()), ("Lead", "Acme Ten"));
    assert!(a.problem.unwrap().contains("not supported yet"));
    assert!(amp_of(Some("{")).problem.is_some());
}

#[test]
fn the_strip_and_the_hardware_faces_are_worked() {
    let mut v = view("vox_strip");
    shot(&v, "vox");
    let does = |what: &'static str| move |a: &Act| matches!(a, Act::Do(d) if d == what);
    let at = place(&v, does("set:tone_style:1")).center();
    press(&mut v, at);
    assert_eq!(value(&v, "tone_style"), 1.0);
    let at = place(&v, |a| matches!(a, Act::Flip(k) if k == "space_on"));
    press(&mut v, at.center());
    assert_eq!(value(&v, "space_on"), 1.0);
    let air = place(&v, |a| matches!(a, Act::Slide(k, ..) if k == "air"));
    let (from, to) = (air.center(), pos2(air.center().x, air.min.y + 7.0));
    drag(&mut v, from, to);
    assert_eq!(value(&v, "air"), 100.0);
    settle(&mut v);
    let curve = &v.fx.as_ref().unwrap().graph.curve;
    assert!(curve.last().unwrap().1 > 1.0, "the curve follows Air");
    shot(&v, "vox-set");

    let mut v = view("opto_leveler");
    shot(&v, "opto");
    let at = place(&v, does("set:mode:1")).center();
    press(&mut v, at);
    assert_eq!(value(&v, "mode"), 1.0);
    let at = place(&v, key("peak")).center();
    drag(&mut v, at, at - vec2(0.0, 40.0));
    assert!(value(&v, "peak") > 40.0);
    shot(&v, "opto-set");
    let v = view("tube_preamp");
    shot(&v, "tube");
}

#[test]
fn the_shaped_noise_reducer_is_shaped_on_its_graph() {
    let mut v = view("shaped_noise");
    shot(&v, "shaped");
    let at = place(&v, |a| matches!(a, Act::Graph(Grip::Node(1), _))).center();
    drag(&mut v, at, at + vec2(30.0, -20.0));
    assert_eq!(last(&v).as_deref(), Some("Noise Shape 2"));
    let up = value(&v, "s2_gain");
    assert!((up - 20.0 * 120.0 / 214.0).abs() < 0.2, "{up}");
    assert!(value(&v, "s2_freq") > 250.0);
    // The node held is the one whose settings are shown.
    assert_eq!(v.fx.as_ref().unwrap().band, 1);
    settle(&mut v);
    shot(&v, "shaped-set");
    let at = place(&v, |a| matches!(a, Act::Graph(Grip::Node(1), _))).center();
    v.double_click(W, H, at);
    assert_eq!(value(&v, "s2_on"), 0.0);
    let at = place(&v, |a| matches!(a, Act::Do(d) if d == "band:4")).center();
    press(&mut v, at);
    let at = place(&v, |a| matches!(a, Act::List(k) if k == "s5_kind"));
    press(&mut v, at.center());
    assert!(v.small.list.is_some());
}

#[test]
fn turning_a_dial_while_a_track_records_automation_writes_its_lane() {
    let mut v = view("limiter");
    v.tracks[0].row.auto = "latch".into();
    v.playhead = 1.0;
    v.playing = true;
    v.tick(0.0);
    let at = place(&v, key("ceiling")).center();
    v.click(W, H, at);
    v.pointer_dragged(W, H, at + vec2(0.0, 20.0));
    v.playhead = 2.0;
    v.pointer_dragged(W, H, at + vec2(0.0, 40.0));
    v.released();
    v.playhead = 3.0;
    v.playing = false;
    v.tick(0.0);
    assert_eq!(last(&v).as_deref(), Some("Record Automation"));
    let auto = serde_json::to_string(&v.session_now().unwrap().tracks[0].envelopes).unwrap();
    assert!(auto.contains("ceiling"), "{auto}");
}
