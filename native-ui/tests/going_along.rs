// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What goes along with something else: markers with their clip, the view with the playhead, and
//! the Levels panel with its size and settings.
#![cfg(feature = "media")]

use aae_native_ui::audio::Audio;
use aae_native_ui::levels_panel;
use aae_native_ui::meters::Readings;
use aae_native_ui::multitrack::lane_width;
use aae_native_ui::shell::{layout, Scene, View};
use aae_native_ui::waveedit::wave_data;
use egui::pos2;

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// A session with one track and two clips of 4 seconds, at 0 and at 10.
fn view() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.clear_session();
    v.choose("View > Multitrack Editor", W, H);
    v.choices.snap = false;
    for at in [0.0, 10.0] {
        let pcm = vec![0.1f32; 4 * 96_000];
        v.playhead = at;
        v.pending_src = Some(aae_native_ui::audio::MediaSrc::Audio(
            Audio::from(pcm.clone()),
            format!("clip {at}"),
        ));
        let wave = wave_data(&format!("clip {at}"), &pcm, 48_000, 2);
        v.insert_audio(false, wave, Some((Audio::from(pcm), 48_000)));
    }
    v
}

fn pick(v: &mut View, label: &str) {
    let b = v.context.as_ref().unwrap().row_named(label, W, H);
    let at = b.unwrap_or_else(|| panic!("no row {label}")).center();
    v.click(W, H, at);
    v.released();
}

fn add_marker(v: &mut View, at: f32) {
    v.playhead = at;
    v.choose("Edit > Markers > Add Cue Marker", W, H);
}

#[test]
fn a_marker_attached_to_a_clip_moves_with_it() {
    let mut v = view();
    add_marker(&mut v, 11.0);
    add_marker(&mut v, 12.0);
    let ids: Vec<String> = v.master.markers.iter().map(|m| m.id.clone()).collect();
    v.picked_markers = vec![ids[0].clone()];
    v.open_context("marker", pos2(600.0, 300.0));
    pick(&mut v, "Attach to Clip");
    assert!(!v.master.markers[0].clip.is_empty(), "{:?}", v.chosen);
    v.choose_clips(&[(0, 1)]);
    v.choose("Clip > Nudge Right", W, H);
    let by = v.tracks[0].clips[1].start - 10.0;
    assert!(by > 0.0, "{:?}", v.chosen);
    assert!((v.master.markers[0].position - 11.0 - by).abs() < 1e-3);
    assert_eq!(v.master.markers[1].position, 12.0, "the other one stays");
    // One undo takes both back.
    v.undo();
    assert_eq!(v.master.markers[0].position, 11.0);
    assert_eq!(v.tracks[0].clips[1].start, 10.0);
    v.redo();

    // It is saved with the clip's id, and still goes along once it is read back.
    let s = v.session_now().unwrap();
    let clip = s.tracks[0].clips[1].id;
    assert_eq!(s.markers[0].clip_id, Some(clip));
    v.open_context("marker", pos2(600.0, 300.0));
    pick(&mut v, "Detach from Clip");
    let at = v.master.markers[0].position;
    v.choose_clips(&[(0, 1)]);
    v.choose("Clip > Nudge Right", W, H);
    assert_eq!(v.master.markers[0].position, at);
}

#[test]
fn new_markers_are_attached_when_the_setting_says_so() {
    let mut v = view();
    v.attach_markers = true;
    add_marker(&mut v, 11.0);
    add_marker(&mut v, 7.0);
    assert!(!v.master.markers[1].clip.is_empty());
    assert!(v.master.markers[0].clip.is_empty(), "no clip is under it");
}

#[test]
fn a_scroll_by_hand_lets_go_of_the_playhead() {
    let mut v = view();
    v.choices.follow = true;
    v.choices.smooth = false;
    let shown = lane_width(layout(W, H).editor) / v.mt_view.pps;
    v.playing = true;
    v.playhead = 0.0;
    v.follow_tick(0);
    v.playhead = shown * 0.95;
    v.follow_tick(100);
    assert!((v.mt_view.start - shown * 0.87).abs() < 0.01, "it pages on");
    // Looking further on holds it, for as long as the playhead is out of view.
    v.mt_view.start = shown * 3.0;
    v.follow_tick(200);
    v.follow_tick(5000);
    assert_eq!(v.mt_view.start, shown * 3.0);
    // Back in view and left alone, it goes on.
    v.mt_view.start = shown * 0.5;
    v.follow_tick(5100);
    v.follow_tick(5200);
    v.follow_tick(5700);
    v.playhead = shown * 1.45;
    v.follow_tick(5800);
    assert!(v.mt_view.start > shown);
}

/// Go to Start and Go to End bring that end of the session into view (issue 493).
#[test]
fn the_ends_of_the_session_come_into_view() {
    use aae_native_ui::shell::Transport;
    let mut v = view();
    v.mt_view.pps = 200.0;
    v.mt_view.start = 2.0;
    let shown = lane_width(layout(W, H).editor) / v.mt_view.pps;
    v.press(Transport::ToEnd);
    assert_eq!(v.playhead, v.end);
    assert!(v.mt_view.start < v.end && v.mt_view.start + shown >= v.end);
    v.press(Transport::ToStart);
    assert_eq!((v.playhead, v.mt_view.start), (0.0, 0.0));
}

#[test]
fn the_waveform_editor_follows_too() {
    let mut v = View::demo(Scene::Waveform);
    v.size = (W, H);
    v.choices.follow = true;
    v.choices.smooth = false;
    let spp = 100.0;
    v.zoom = Some((0.0, spp));
    v.playing = true;
    v.playhead = 0.0;
    v.follow_tick(0);
    assert_eq!(v.zoom, Some((0.0, spp)));
    v.playhead = 6.0;
    v.follow_tick(100);
    let rate = f64::from(v.wave.rate);
    assert_eq!(v.zoom, Some((6.0 * rate - 20.0 * spp, spp)));
    // A hand scroll holds it until playing starts again.
    v.zoom = Some((0.0, spp));
    v.follow_tick(200);
    v.follow_tick(9000);
    assert_eq!(v.zoom, Some((0.0, spp)));
    v.choices.smooth = true;
    v.playing = false;
    v.tick(0.01);
    v.playing = true;
    v.follow_tick(9100);
    assert!(v.zoom.unwrap().0 > 4.0 * rate);
}

#[test]
fn the_levels_panel_clears_its_lights_and_changes_its_range() {
    let dir = std::env::temp_dir().join(format!("aae-levels-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = view();
    v.settings_dir = Some(dir.clone());
    let loud = || Readings {
        master: [1.2, 0.3],
        tracks: vec![[1.1, 1.1]],
        ..Default::default()
    };
    v.board
        .feed(Some(&loud()), &Default::default(), (1, 0), 0.03);
    assert!(v.board.master[0].over && v.board.tracks[0][0].over);
    // The lights over a track's meter clear that track only.
    let e = layout(W, H).editor;
    v.click(W, H, pos2(e.min.x + 196.0, e.min.y + 96.0 + 8.0));
    v.released();
    assert!(v.board.master[0].over && !v.board.tracks[0][0].over);
    let l = v.dock.rect(W, H, levels_panel::ID);
    v.click(W, H, pos2(l.max.x - 68.0, l.min.y + 55.0));
    v.released();
    assert!(!v.board.master[0].over);
    v.right_click(W, H, l.center());
    pick(&mut v, "-24 dB");
    assert_eq!(v.board.manner.range, 24.0);
    let mut later = view();
    later.settings_dir = Some(dir.clone());
    later.load_settings();
    assert_eq!(later.board.manner.range, 24.0);
    std::fs::remove_dir_all(&dir).unwrap();
    // A tall panel stands its meters up.
    let tall = egui::Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(120.0, 500.0));
    assert!(levels_panel::upright(tall) && !levels_panel::upright(l));
}

#[test]
fn the_waveform_editor_says_what_the_file_is_and_shows_a_take_as_it_grows() {
    use aae_native_ui::meters::LiveWave;
    let dir = std::env::temp_dir().join(format!("aae-about-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("talk.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(&path, spec).unwrap();
    (0..48_000 * 4).for_each(|_| w.write_sample(0i16).unwrap());
    w.finalize().unwrap();
    let mut v = View::demo(Scene::Waveform);
    v.size = (W, H);
    v.add_file(aae_native_ui::media::wave_data(&path).unwrap());
    let green = |v: &View| {
        let all = aae_native_ui::render_view(1600, 900, 1.0, v).to_rgba();
        let e = layout(W, H).editor;
        let row = |y: usize| &all[y * 1600 * 4..(y + 1) * 1600 * 4];
        (e.min.y as usize + 75..e.max.y as usize - 80)
            .map(|y| {
                let px = row(y).chunks(4).enumerate();
                px.filter(|(x, p)| {
                    e.contains(pos2(*x as f32, y as f32)) && p[..3] == [0x3d, 0x8f, 0x6a]
                })
                .count()
            })
            .sum::<usize>()
    };
    let words = |v: &View| {
        let a = v.about_open_file();
        (a.0, a.1)
    };
    assert_eq!(words(&v), ("32-bit".into(), true));
    let row = v.files.len() - 1;
    v.files[row].path = Some(path);
    assert_eq!(words(&v), ("16-bit".into(), false));
    let quiet = green(&v);
    // A take from the first second on.
    v.recording = true;
    v.taking = Some(aae_native_ui::taking::Taking {
        wave: None,
        multitrack: false,
        from: 1.0,
        peak: 0.0,
        seconds: 1.0,
        keys_only: false,
    });
    let mut live = LiveWave::default();
    let block: Vec<i16> = [-16_000, 16_000].repeat(48_000 / 32);
    live.push(1, 48_000, 32, &block);
    v.live_takes.insert("wave".into(), live);
    assert!(green(&v) > quiet + 50_000, "{} {quiet}", green(&v));
    if let Ok(dir) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, &v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(format!("{dir}/take.png"), png).unwrap();
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
