// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Zooming and scrolling the Multitrack lanes moves what a click lands on.

use aae_native_ui::keys::Press;
use aae_native_ui::multitrack::{hit, lane_width, max_down, time_at, Hit};
use aae_native_ui::shell::{layout, Scene, View, WaveKey};

#[test]
fn the_wheel_and_keys_zoom_and_scroll() {
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Multitrack);
    let l = layout(w, h);
    let lane = l.editor.min.x + 214.0;
    let at = egui::pos2(lane + 300.0, l.editor.min.y + 120.0);
    let held = time_at(l.editor, v.mt_view, at.x);
    v.zoom_wheel(w, h, at, 1.25);
    assert!(v.mt_view.pps > 46.875);
    assert!((time_at(l.editor, v.mt_view, at.x) - held).abs() < 1e-3);

    v.wheel_sideways(w, h, at, -200.0);
    let ruler = egui::pos2(lane + 1.0, l.editor.min.y + 80.0);
    match hit(l.editor, &v.tracks, &v.master.buses, v.mt_view, ruler) {
        Hit::Ruler(t) => assert!(t > 3.0, "{t}"),
        other => panic!("{other:?}"),
    }

    v.wave_key(w, h, WaveKey::Start);
    assert_eq!((v.mt_view.start, v.playhead), (0.0, 0.0));
    v.end = 1000.0;
    v.choose("View > Zoom > Zoom Out Full", w, h);
    assert!((v.mt_view.pps * 1000.0 - lane_width(l.editor)).abs() < 1.0);
}

#[test]
fn many_tracks_scroll_and_split_all_cuts_every_clip_under_the_playhead() {
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Multitrack);
    let l = layout(w, h);
    let head = egui::pos2(l.editor.min.x + 40.0, l.editor.min.y + 96.0 + 40.0);
    let lanes = egui::pos2(l.editor.max.x - 60.0, head.y);
    v.wheel(w, h, lanes, -12.5);
    assert_eq!(
        v.mt_view.down, 0.0,
        "three tracks fit, so nothing to scroll"
    );
    for _ in 0..12 {
        assert!(v.add_track());
    }
    v.wheel(w, h, lanes, -4.8);
    assert_eq!(v.mt_view.down, 192.0);
    assert_eq!(
        hit(l.editor, &v.tracks, &v.master.buses, v.mt_view, head),
        Hit::Header(2)
    );
    v.wheel(w, h, lanes, -1e6);
    assert_eq!(
        v.mt_view.down,
        max_down(
            l.editor,
            aae_native_ui::rows::length(&v.tracks, &v.master.buses),
            0.0
        )
    );

    let clips = |v: &View| v.tracks.iter().map(|t| t.clips.len()).sum::<usize>();
    v.playhead = 5.5;
    let before = clips(&v);
    v.choose("Clip > Split All Clips at Playhead", w, h);
    assert_eq!(clips(&v), before + 3);
    v.undo();
    assert_eq!(clips(&v), before);
}

#[test]
fn the_video_bar_scrubs_and_its_grip_moves_the_start() {
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Multitrack);
    let l = layout(w, h);
    let lane = l.editor.min.x + 214.0;
    let row = l.editor.min.y + 96.0 + 9.0;
    assert_eq!(v.timeline().head, 0.0);
    assert!(v.set_video("show.mp4".into()));
    assert_eq!(v.timeline().head, 18.0);

    let body = egui::pos2(lane + 5.0 * 46.875, row);
    assert!(matches!(
        hit(l.editor, &v.tracks, &v.master.buses, v.timeline(), body),
        Hit::VideoBar(_)
    ));
    v.click(w, h, body);
    v.released();
    assert!((v.playhead - 5.0).abs() < 0.01);

    v.click(w, h, egui::pos2(lane + 4.0, row));
    v.pointer_dragged(w, h, egui::pos2(lane + 4.0 + 2.0 * 46.875, row));
    v.released();
    assert!((v.master.video.as_ref().unwrap().offset - 2.0).abs() < 0.01);
    v.undo();
    assert_eq!(v.master.video.as_ref().unwrap().offset, 0.0);
}

#[test]
fn zoom_to_selection_and_double_click_on_the_waveform() {
    let (w, h) = (1600.0, 900.0);
    let l = layout(w, h);
    let mut v = View::demo(Scene::Multitrack);
    v.mt_selection = Some((4.0, 6.0));
    v.choose("View > Zoom > Zoom to Selection", w, h);
    assert_eq!(v.mt_view.start, 4.0);
    assert!((v.mt_view.pps * 2.0 - lane_width(l.editor)).abs() < 0.1);

    let mut v = View::demo(Scene::Waveform);
    let at = egui::pos2(l.editor.center().x, l.editor.center().y);
    v.double_click(w, h, at);
    assert_eq!(v.selection, Some((0.0, v.wave.length as f64)));
    let quarter = v.wave.length as f64 / 4.0;
    v.selection = Some((quarter, 2.0 * quarter));
    v.choose("View > Zoom > Zoom to Selection", w, h);
    assert_eq!(v.zoom.map(|z| z.0), Some(quarter));
}

#[test]
fn export_selected_clips_needs_a_clip_and_opens_the_mixdown_box() {
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Multitrack);
    v.choose("File > Export > Selected Clips...", w, h);
    assert!(v.dialog.is_none());
    v.selected_clip = Some((0, 1));
    v.choose("File > Export > Selected Clips...", w, h);
    assert!(v.dialog.is_some());
    assert!(v.selected_clip_sources(48000).len() <= 1);
    assert_eq!(v.tracks[0].clips.len(), 2, "the session is left as it was");
}

#[test]
fn track_stems_are_asked_for_in_the_multitrack_only() {
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Waveform);
    v.choose("File > Export > Track Stems...", w, h);
    assert!(!v.want_stems);
    let mut v = View::demo(Scene::Multitrack);
    v.choose("File > Export > Track Stems...", w, h);
    assert!(v.want_stems);
    // The demo tracks have no real audio, so there is nothing to write and the tracks stay.
    assert!(v
        .stem_requests(std::path::Path::new("/nonexistent"), 48000)
        .is_err());
    assert_eq!(v.tracks[0].clips.len(), 2);
}

#[test]
fn clip_edges_trim_and_fade_handles_drag_as_one_step_each() {
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Multitrack);
    let l = layout(w, h);
    let lane = l.editor.min.x + 214.0;
    let x = |t: f32| lane + t * 46.875;
    let y = |inside: f32| l.editor.min.y + 96.0 + inside;
    let first = v.tracks[0].clips[0].clone();

    // The left edge, dragged one second in.
    v.click(w, h, egui::pos2(x(first.start) + 1.0, y(60.0)));
    v.pointer_dragged(w, h, egui::pos2(x(first.start + 1.0), y(60.0)));
    v.released();
    let c = &v.tracks[0].clips[0];
    assert!((c.start - first.start - 1.0).abs() < 0.01);
    assert!((c.offset - first.offset - 1.0).abs() < 0.01);
    assert!((c.start + c.length - first.start - first.length).abs() < 0.01);
    v.undo();
    let c = &v.tracks[0].clips[0];
    assert_eq!(
        (c.start, c.offset, c.length),
        (first.start, first.offset, first.length)
    );

    // The fade-in handle, dragged to two seconds, then cleared with a double press.
    let handle = x(first.start + first.look.fade_in.length) + 10.0;
    v.click(w, h, egui::pos2(handle, y(22.0)));
    v.pointer_dragged(w, h, egui::pos2(x(first.start + 2.0) + 10.0, y(22.0)));
    v.released();
    assert!((v.tracks[0].clips[0].look.fade_in.length - 2.0).abs() < 0.01);
    v.double_click(w, h, egui::pos2(x(first.start + 2.0) + 10.0, y(22.0)));
    v.released();
    assert_eq!(v.tracks[0].clips[0].look.fade_in.length, 0.0);
}

#[test]
fn playhead_keys_step_and_jump_between_edges() {
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Multitrack);
    let edge = v.tracks[0].clips[0].start;
    v.playhead = 0.0;
    v.end = 20.0;
    let alt_right = Press {
        ctrl: false,
        alt: true,
        shift: false,
        key: "ArrowRight".into(),
    };
    v.key_pressed(&alt_right, w, h);
    assert!(v.playhead > 0.0 && v.playhead <= edge + 0.001);
    let here = v.playhead;
    v.wave_key(w, h, WaveKey::Right);
    assert!((v.playhead - here - 1.0 / 46.875).abs() < 1e-4);
}

#[test]
fn a_dragged_clip_snaps_crossfades_and_can_change_track() {
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Multitrack);
    let l = layout(w, h);
    let lane = l.editor.min.x + 214.0;
    let x = |t: f32| lane + t * 46.875;
    let y = |track: f32| l.editor.min.y + 96.0 + track * 96.0 + 60.0;
    let (a, b) = (v.tracks[0].clips[0].clone(), v.tracks[0].clips[1].clone());
    let a_end = a.start + a.length;
    v.playhead = 100.0;

    // Dropped five pixels past the first clip's end, it lands on the end.
    v.click(w, h, egui::pos2(x(b.start + 1.0), y(0.0)));
    v.pointer_dragged(w, h, egui::pos2(x(a_end + 1.0) + 5.0, y(0.0)));
    v.released();
    assert!((v.tracks[0].clips[1].start - a_end).abs() < 1e-3);
    v.undo();
    assert!((v.tracks[0].clips[1].start - b.start).abs() < 1e-3);

    // Dropped over the first clip, the two crossfade; undo takes both back in one step.
    v.choices.snap = false;
    v.click(w, h, egui::pos2(x(b.start + 1.0), y(0.0)));
    v.pointer_dragged(w, h, egui::pos2(x(a_end - 0.5 + 1.0), y(0.0)));
    v.released();
    assert!((v.tracks[0].clips[0].look.fade_out.length - 0.5).abs() < 0.03);
    v.undo();
    assert_eq!(v.tracks[0].clips[0].look, a.look);

    // Over the third track it goes there, as one step.
    let counts = |v: &View| v.tracks.iter().map(|t| t.clips.len()).collect::<Vec<_>>();
    let before = counts(&v);
    v.click(w, h, egui::pos2(x(b.start + 1.0), y(0.0)));
    v.pointer_dragged(w, h, egui::pos2(x(b.start + 1.0), y(1.0)));
    v.pointer_dragged(w, h, egui::pos2(x(b.start + 1.0), y(2.0)));
    v.released();
    assert_eq!(counts(&v), vec![before[0] - 1, before[1], before[2] + 1]);
    v.undo();
    assert_eq!(counts(&v), before);
}
