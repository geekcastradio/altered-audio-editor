// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The dialogs that ask for a few numbers: what they show, what they refuse and what they do.
#![cfg(feature = "media")]

use aae_native_ui::shell::{Scene, View};
use std::sync::Arc;

const W: f32 = 1600.0;
const H: f32 = 900.0;

const FIELDS: [&str; 4] = [
    "number:value",
    "number:frequency",
    "number:level",
    "words:name",
];

/// Types in one field of the open dialog, as the keyboard does.
fn put(v: &mut View, field: &str, text: &str) {
    let p = v.modal_placed(W, H).expect("a dialog");
    let at = p.body.hits_of(field).expect(field).center();
    v.click(W, H, at);
    v.small.typing.as_mut().expect("typing").2 = text.into();
}

/// Presses what does `act` in the dialog or under it.
fn press(v: &mut View, act: &str) {
    let p = v.modal_placed(W, H).expect("a dialog");
    let at = p.body.hits_of(act).or(p.feet.hits_of(act));
    let at = at.unwrap_or_else(|| panic!("{act} cannot be pressed"));
    v.click(W, H, at.center());
}

fn says(v: &View, what: &str) -> bool {
    let words = v.modal_placed(W, H).expect("a dialog").body.words();
    words.join(" ").contains(what)
}

/// Opens `path`, types `texts` in its fields in order, and presses its main button.
fn answer(v: &mut View, path: &str, texts: &[&str]) {
    v.choose(path, W, H);
    let p = v.modal_placed(W, H).expect("a dialog");
    let fields = FIELDS.iter().filter(|f| p.body.hits_of(f).is_some());
    for (f, t) in fields.zip(texts) {
        put(v, f, t);
    }
    press(v, "apply");
    assert!(v.modal.is_none(), "{:?}", v.chosen);
}

fn shot(v: &View, name: &str) {
    if let Ok(to) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(W as usize, H as usize, 1.0, v);
        let png = aae_native_ui::encode_png(W as u32, H as u32, &c.to_rgba());
        std::fs::write(std::path::Path::new(&to).join(name), png).unwrap();
    }
}

/// A file of `left` and `right`, held level.
fn file(left: f32, right: f32) -> View {
    let mut v = View::demo(Scene::Waveform);
    let wave = v.wave.clone();
    let pcm = [left, right].repeat(48_000);
    v.open_audio(&wave, Arc::new(pcm), 48_000);
    v
}

fn peaks(v: &View) -> [f32; 2] {
    let all = v.wave_doc.as_ref().unwrap().render_all();
    let of = |n: usize| {
        all.iter()
            .skip(n)
            .step_by(2)
            .fold(0f32, |m, x| m.max(x.abs()))
    };
    [of(0), of(1)]
}

/// Waits for what the open dialog is working out.
fn wait(v: &mut View) {
    while v.modal_tick() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn undo_label(v: &View) -> Option<String> {
    v.history.snapshot().undo_label.map(|l| l.to_string())
}

/// Three clips on two tracks in a session of its own, with something behind each.
fn session() -> View {
    use aae_native_ui::audio::MediaSrc;
    let mut v = View::demo(Scene::Multitrack);
    v.clear_session();
    v.scene = Scene::Multitrack;
    v.name = "Episode".into();
    for (n, at) in [0.0f32, 10.0, 20.0].into_iter().enumerate() {
        let tone = vec![0.1f32; 96_000 * 2];
        let wave = aae_native_ui::waveedit::wave_data("a", &tone, 48_000, 2);
        let audio = aae_native_ui::audio::Audio::from(tone);
        v.pending_src = Some(MediaSrc::Audio(audio.clone(), "a".into()));
        v.playhead = at;
        let _ = n;
        v.insert_audio(false, wave, Some((audio, 48_000)));
    }
    v
}

fn starts(v: &View) -> Vec<Vec<f32>> {
    v.tracks
        .iter()
        .map(|t| {
            t.clips
                .iter()
                .map(|c| (c.start * 100.0).round() / 100.0)
                .collect()
        })
        .collect()
}

#[test]
fn room_is_made_and_closed_on_every_track() {
    let mut v = session();
    let was = starts(&v);
    assert_eq!(was.iter().map(Vec::len).sum::<usize>(), 3, "{was:?}");
    answer(&mut v, "Multitrack > Close Dead Space...", &["0.5"]);
    let mut now: Vec<f32> = starts(&v).concat();
    now.sort_by(f32::total_cmp);
    assert_eq!(now, [0.0, 2.5, 5.0], "{:?}", v.chosen);
    v.undo();
    assert_eq!(starts(&v), was);
    v.playhead = 11.0;
    answer(&mut v, "Effects > Generate > Silence...", &["0:04"]);
    let mut now: Vec<f32> = starts(&v).concat();
    now.sort_by(f32::total_cmp);
    assert_eq!(now, [0.0, 10.0, 15.0, 24.0], "{:?}", v.chosen);
}

#[test]
fn session_properties_and_ad_slots_are_edits() {
    let mut v = session();
    let rename = |v: &mut View| {
        answer(v, "Multitrack > Session Properties...", &["Episode 12"]);
    };
    // A session with a file goes by the file's name.
    rename(&mut v);
    assert_eq!(v.name, "Episode", "{:?}", v.chosen);
    v.undo();
    v.unsaved_new = true;
    rename(&mut v);
    assert_eq!(v.name, "Episode 12", "{:?}", v.chosen);
    v.undo();
    assert_eq!(v.name, "Episode");
    v.playhead = 4.0;
    answer(&mut v, "Edit > Markers > Add Ad Slot...", &["45"]);
    let m = v.master.markers.last().expect("a marker");
    assert_eq!(
        (m.name.as_str(), m.position, m.duration),
        ("Ad 1", 4.0, 45.0)
    );
}

#[test]
fn a_tone_goes_on_the_track_at_the_playhead() {
    let mut v = session();
    v.selected_track = Some(0);
    v.playhead = 30.0;
    answer(&mut v, "Effects > Generate > Tone...", &["3", "440", "-12"]);
    let c = v.tracks[0]
        .clips
        .iter()
        .find(|c| c.start == 30.0)
        .expect("the tone's clip");
    assert!((c.length - 3.0).abs() < 1e-3);
    assert_eq!(c.name, "Tone 440 Hz");
}

#[test]
fn normalize_shows_the_levels_and_raises_both_sides_or_each() {
    let mut v = file(0.25, 0.125);
    v.choose("Effects > Amplitude > Normalize...", W, H);
    wait(&mut v);
    assert!(says(&v, "-12.0"), "the left side's peak");
    assert!(says(&v, "-18.1"), "the right side's peak");
    shot(&v, "qb-normalize.png");
    assert!(says(&v, "+11.04 dB. Highest peak afterwards: -1.0 dB."));
    press(&mut v, "apply");
    let [a, b] = peaks(&v);
    assert!((a - 0.8913).abs() < 0.005 && (b - 0.4456).abs() < 0.005);
    let label = undo_label(&v).unwrap();
    assert!(label.starts_with("Normalize to -1.0 dB"), "{label}");
    // Again: it says it is there already and cannot be pressed.
    v.choose("Effects > Amplitude > Normalize...", W, H);
    wait(&mut v);
    assert!(says(&v, "Already at"));
    let p = v.modal_placed(W, H).unwrap();
    assert!(p.feet.hits_of("apply").is_none());
    // Each side on its own brings the right one up too.
    press(&mut v, "sides:");
    press(&mut v, "apply");
    let [a, b] = peaks(&v);
    assert!(
        (a - 0.8913).abs() < 0.005 && (b - 0.8913).abs() < 0.005,
        "{a} {b}"
    );
    v.undo();
    assert!((peaks(&v)[1] - 0.4456).abs() < 0.005);
}

#[test]
fn a_target_that_would_clip_is_said_while_it_is_typed() {
    let mut v = file(0.5, 0.5);
    v.choose("Effects > Amplitude > Normalize...", W, H);
    wait(&mut v);
    v.modal_act("kind:1");
    put(&mut v, "number:value", "-0.1");
    assert!(!says(&v, "Enter a target"));
    put(&mut v, "number:value", "7");
    assert!(says(&v, "Enter a target between"));
    v.modal_act("close");
    assert_eq!(undo_label(&v), None);
}

#[test]
fn amplify_and_stretch_do_what_is_typed_and_refuse_nonsense() {
    let mut v = file(0.25, 0.25);
    answer(&mut v, "Effects > Amplitude > Amplify...", &["6"]);
    assert!((peaks(&v)[0] - 0.4988).abs() < 0.002);
    assert_eq!(undo_label(&v).as_deref(), Some("Amplify +6.0 dB"));
    v.choose("Effects > Amplitude > Amplify...", W, H);
    put(&mut v, "number:value", "loud");
    let p = v.modal_placed(W, H).unwrap();
    assert!(p.feet.hits_of("apply").is_none());
    v.modal_act("close");
    let path = "Effects > Pitch and Time > Stretch Selection or File...";
    v.choose(path, W, H);
    assert!(says(&v, "New length for the whole file, now 1.000 s."));
    put(&mut v, "number:value", "9");
    assert!(says(&v, "a quarter to four times"));
    put(&mut v, "number:value", "1.5");
    press(&mut v, "apply");
    let long = v.wave_doc.as_ref().unwrap().length();
    assert!(long.abs_diff(72_000) < 10, "{long}");
}

#[test]
fn a_time_selection_can_be_silenced_where_it_is() {
    let mut v = session();
    v.mt_selection = Some((10.5, 11.0));
    v.choose("Multitrack > Insert Silence at Playhead...", W, H);
    assert!(says(&v, "Replaces the time selection with silence"));
    shot(&v, "qb-silence.png");
    let p = v.modal_placed(W, H).unwrap();
    assert!(
        p.body.hits_of("number:value").is_none(),
        "no length to give"
    );
    press(&mut v, "apply");
    let mut now: Vec<f32> = starts(&v).concat();
    now.sort_by(f32::total_cmp);
    assert_eq!(now, [0.0, 10.0, 11.0, 20.0], "{:?}", v.chosen);
}

#[test]
fn sync_tracks_says_what_is_wrong_and_keeps_the_picks() {
    let mut v = session();
    while v.tracks.len() < 2 {
        v.add_track();
    }
    v.selected_track = Some(1);
    v.choose("Multitrack > Sync Tracks...", W, H);
    shot(&v, "qb-sync.png");
    v.modal_act("first:1");
    assert!(says(&v, "Pick two different tracks."));
    v.modal_act("first:0");
    press(&mut v, "measure");
    wait(&mut v);
    assert!(v.modal.is_some(), "it stays open to try again");
    let p = v.modal_placed(W, H).unwrap();
    assert!(p.feet.hits_of("apply").is_none(), "nothing to move yet");
}

#[test]
fn the_phase_wheel_takes_two_colours() {
    let mut v = View::demo(Scene::Multitrack);
    v.show_panel("phase-wheel");
    let b = v.dock.rect(W, H, "phase-wheel");
    v.right_click(W, H, b.center());
    assert!(v.modal.is_some(), "a right press asks for the colors");
    put(&mut v, "words:low", "zz");
    v.small_commit();
    assert!(says(&v, "Type a color"));
    put(&mut v, "words:low", "00ff00");
    v.small_commit();
    assert!(!says(&v, "Type a color"));
    press(&mut v, "default");
    press(&mut v, "close");
    assert!(v.modal.is_none());
}

#[test]
fn the_welcome_shows_once_and_only_what_is_new_after_that() {
    use aae_native_ui::welcome_box::{pages, Welcome};
    // Every page of the web interface's list was read: none empty, each newer than the last.
    let all = pages();
    assert!(all.len() >= 8);
    assert!(all
        .iter()
        .all(|p| !p.title.is_empty() && !p.body.is_empty()));
    assert!(all.windows(2).all(|p| p[0].rev < p[1].rev));
    assert!(all.iter().filter(|p| p.image.is_some()).count() >= 6);
    let dir = std::env::temp_dir().join(format!("aae-welcome-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = View::demo(Scene::Empty);
    v.settings_dir = Some(dir.clone());
    v.open_welcome();
    assert!(says(&v, "A free audio editor"));
    v.modal_act("next");
    shot(&v, "qb-welcome.png");
    v.modal_act("back");
    for _ in 1..all.len() {
        press(&mut v, "next");
    }
    press(&mut v, "close");
    v.open_welcome();
    assert!(v.modal.is_none(), "it was seen");
    let seen = serde_json::json!({ "welcomeRev": all[all.len() - 2].rev });
    let w = Welcome::plan(Some(&seen)).unwrap();
    assert_eq!(w.title(), all.last().unwrap().title);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn every_one_of_them_fits_its_box() {
    let mut v = session();
    v.mt_selection = None;
    for (n, path) in [
        "Multitrack > Session Properties...",
        "Effects > Generate > Tone...",
        "Effects > Generate > Noise...",
        "Multitrack > Close Dead Space...",
        "Edit > Markers > Add Ad Slot...",
    ]
    .iter()
    .enumerate()
    {
        v.choose(path, W, H);
        shot(&v, &format!("qb-{n}.png"));
        let p = v.modal_placed(W, H).expect(path);
        assert!(p.outer.max.y < H, "{path}");
        assert!(p.feet.hits_of("apply").is_some(), "{path}");
        v.close_modal();
    }
}

#[test]
fn the_spectrum_takes_colours_of_ones_own() {
    let mut v = file(0.5, 0.5);
    v.spectral_act("colours:", W, H);
    assert!(says(&v, "Loud"));
    put(&mut v, "words:high", "#ffffff");
    v.small_commit();
    assert_eq!(v.spectrum.scheme[2], "#ffffff");
    press(&mut v, "default");
    assert_eq!(v.spectrum.scheme, ["", "", ""]);
}
