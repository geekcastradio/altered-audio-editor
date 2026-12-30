// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Clip menu: groups, Loop Clip, Make Unique Copy and Merge Clips.
#![cfg(feature = "media")]

use aae_native_ui::audio::{Audio, MediaSrc};
use aae_native_ui::shell::{Scene, View};

/// A session with one track of two clips of 2 s, at 0 and 3 s, both selected.
fn setup() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.clear_session();
    v.scene = Scene::Multitrack;
    for at in [0.0f32, 3.0] {
        let tone = vec![0.1f32; 96_000 * 2];
        let wave = aae_native_ui::waveedit::wave_data("a", &tone, 48_000, 2);
        let audio = Audio::from(tone);
        v.pending_src = Some(MediaSrc::Audio(audio.clone(), "a".into()));
        v.playhead = at;
        v.insert_audio(false, wave, Some((audio, 48_000)));
    }
    let t = v.selected_track.expect("a track");
    v.choose_clips(&[(t, 0), (t, 1)]);
    v
}

fn run(v: &mut View, path: &str) {
    v.choose(path, 1600.0, 900.0);
}

#[test]
fn clips_group_ungroup_and_a_click_takes_the_group() {
    let mut v = setup();
    let t = v.selected_track.unwrap();
    run(&mut v, "Clip > Group > Group Clips");
    assert!(
        v.tracks[t].clips.iter().all(|c| c.more.grouped),
        "{:?}",
        v.chosen
    );
    run(&mut v, "Clip > Group > Ungroup Selected Clips");
    assert!(v.tracks[t].clips.iter().all(|c| !c.more.grouped));
    run(&mut v, "Edit > Undo");
    assert!(v.tracks[t].clips.iter().all(|c| c.more.grouped));
}

#[test]
fn a_clip_loops_and_stops() {
    let mut v = setup();
    let t = v.selected_track.unwrap();
    run(&mut v, "Clip > Loop Clip");
    assert!(
        v.tracks[t].clips.iter().all(|c| c.looped.is_some()),
        "{:?}",
        v.chosen
    );
    run(&mut v, "Clip > Loop Clip");
    assert!(v.tracks[t].clips.iter().all(|c| c.looped.is_none()));
}

#[test]
fn two_clips_merge_into_one() {
    let mut v = setup();
    let t = v.selected_track.unwrap();
    run(&mut v, "Clip > Merge Clips");
    v.wait_bounce();
    assert_eq!(v.tracks[t].clips.len(), 1, "{:?}", v.chosen);
    let c = &v.tracks[t].clips[0];
    assert!(c.start.abs() < 0.001 && (c.length - 5.0).abs() < 0.001);
    run(&mut v, "Edit > Undo");
    assert_eq!(v.tracks[t].clips.len(), 2);
}

#[test]
fn a_unique_copy_needs_a_saved_session_and_writes_its_own_file() {
    let mut v = setup();
    let t = v.selected_track.unwrap();
    v.session_source = None;
    v.save_to = None;
    run(&mut v, "Clip > Make Unique Copy");
    assert!(v
        .chosen
        .as_deref()
        .unwrap_or("")
        .starts_with("Save the session"));
    let dir = std::env::temp_dir().join(format!("aae-unique-{}", std::process::id()));
    v.save_to = Some(dir.join("show.altaudio"));
    let before = v.tracks[t].clips[0].media;
    run(&mut v, "Clip > Make Unique Copy");
    assert_ne!(v.tracks[t].clips[0].media, before, "{:?}", v.chosen);
    assert_eq!(
        std::fs::read_dir(dir.join("Clip Copies")).unwrap().count(),
        2
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_unique_copy_of_a_looped_grouped_clip_keeps_its_loop_and_group() {
    let mut v = setup();
    let t = v.selected_track.unwrap();
    run(&mut v, "Clip > Group > Group Clips");
    run(&mut v, "Clip > Loop Clip");
    let dir = std::env::temp_dir().join(format!("aae-unique-loop-{}", std::process::id()));
    v.save_to = Some(dir.join("show.altaudio"));
    // Trim one second off the front of what the loop repeats, so it starts inside the file.
    for c in &mut v.tracks[t].clips {
        c.looped = Some((1.0, 1.0));
        c.offset = 1.5;
    }
    run(&mut v, "Clip > Make Unique Copy");
    for c in &v.tracks[t].clips {
        assert!(c.more.grouped, "the group is lost: {:?}", v.chosen);
        let (from, long) = c.looped.expect("still looped");
        assert!(
            from.abs() < 0.001 && (long - 1.0).abs() < 0.001,
            "{from} {long}"
        );
        assert!((c.offset - 0.5).abs() < 0.001, "{}", c.offset);
    }
    let s = v.session_now().expect("a session");
    for c in &s.tracks[t].clips {
        assert!(c.group.is_some());
        assert_eq!(c.source_in, 0);
        assert_eq!(c.source_out, 48_000);
        assert_eq!(c.looped.expect("looped").phase, 24_000);
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_mix_still_being_made_is_dropped_with_its_session() {
    let mut v = setup();
    run(&mut v, "Multitrack > Bounce to New Track > Entire Session");
    assert!(v.bouncing.is_some(), "{:?}", v.chosen);
    v.clear_session();
    v.wait_bounce();
    assert!(v.tracks.is_empty());
}

#[test]
fn a_clip_takes_a_color_and_gives_it_back() {
    let mut v = setup();
    let t = v.selected_track.unwrap();
    run(&mut v, "Clip > Clip Color...");
    v.modal_act("swatch:--clip-3");
    let tint = v.tracks[t].clips[0].more.tint;
    assert!(tint.is_some(), "{:?}", v.chosen);
    assert_eq!(tint, v.tracks[t].clips[1].more.tint);
    run(&mut v, "Clip > Clip Color...");
    v.modal_act("swatch:");
    assert_eq!(v.tracks[t].clips[0].more.tint, None);
    run(&mut v, "Edit > Undo");
    assert_eq!(v.tracks[t].clips[0].more.tint, tint);
}

#[test]
fn a_two_channel_clip_splits_onto_two_tracks() {
    let mut v = setup();
    let t = v.selected_track.unwrap();
    let before = v.tracks.len();
    run(&mut v, "Clip > Split Channels to Tracks");
    assert_eq!(v.tracks.len(), before + 2, "{:?}", v.chosen);
    assert!(v.tracks[t].clips.iter().all(|c| c.muted));
    assert_eq!(v.tracks[t + 1].clips.len(), 2);
    assert_eq!(v.tracks[t + 2].clips.len(), 2);
    run(&mut v, "Edit > Undo");
    assert_eq!(v.tracks.len(), before);
}

#[test]
fn a_sessions_audio_is_listed_once_and_leaves_with_the_next_session() {
    let mut v = setup();
    let t = v.selected_track.unwrap();
    let m = v.tracks[t].clips[0].media.unwrap();
    v.files.clear();
    let mut paths = vec![String::new(); m + 1];
    paths[m] = "/show/host.wav".into();
    v.list_session_files(&paths, &[]);
    v.list_session_files(&paths, &[]);
    assert_eq!(v.files.len(), 1);
    assert!(v.files[0].doc.is_some(), "it can be edited");
    run(&mut v, "Clip > Show in Files Panel");
    assert_eq!(v.selected_file, Some(0), "{:?}", v.chosen);
    v.list_session_files(&[], &[]);
    assert!(v.files.is_empty());
}

#[test]
fn a_file_the_timeline_uses_asks_before_it_goes() {
    let mut v = setup();
    let t = v.selected_track.unwrap();
    let m = v.tracks[t].clips[0].media.unwrap();
    v.files.clear();
    let mut paths = vec![String::new(); m + 1];
    paths[m] = "/show/host.wav".into();
    v.list_session_files(&paths, &[]);
    let clips = |v: &View| v.tracks.iter().map(|t| t.clips.len()).sum::<usize>();
    let before = clips(&v);
    let using = v.tracks.iter().flat_map(|t| &t.clips);
    let using = using.filter(|c| c.media == Some(m)).count();
    assert!(using > 0);
    // Nothing goes while the question is open, and Keep It keeps both.
    for answer in ["Cancel", "Keep It"] {
        v.pick_files(&[0]);
        v.close_picked_files();
        assert!(v.dialog.is_some());
        assert_eq!((v.files.len(), clips(&v)), (1, before));
        v.remove_used(answer);
        assert!(v.dialog.is_none());
        assert_eq!((v.files.len(), clips(&v)), (1, before), "{answer}");
    }
    v.pick_files(&[0]);
    v.close_picked_files();
    v.remove_used("Remove with Clips");
    assert_eq!((v.files.len(), clips(&v)), (0, before - using));
    // One step back brings the file and its clips, and one forward takes them again.
    assert_eq!(v.undo().as_deref(), Some("Remove File and Clips"));
    assert_eq!((v.files.len(), clips(&v)), (1, before));
    v.redo();
    assert_eq!((v.files.len(), clips(&v)), (0, before - using));
}

#[test]
fn music_ducks_under_the_voice_and_the_effect_comes_off_again() {
    let mut v = setup();
    let voice = v.selected_track.unwrap();
    let tone = vec![0.1f32; 96_000 * 2];
    let wave = aae_native_ui::waveedit::wave_data("bed", &tone, 48_000, 2);
    let audio = Audio::from(tone);
    v.pending_src = Some(MediaSrc::Audio(audio.clone(), "bed".into()));
    v.playhead = 0.0;
    v.insert_audio(true, wave, Some((audio, 48_000)));
    let music = v.selected_track.unwrap();
    assert_ne!(music, voice);
    run(&mut v, "Multitrack > Duck Music Under Voice...");
    v.modal_act("duck:medium");
    assert!(!v.tracks[music].chain.is_empty(), "{:?}", v.chosen);
    assert!(v.tracks[voice].chain.is_empty());
    let slots = v.tracks[music].chain.len();
    run(&mut v, "Multitrack > Duck Music Under Voice...");
    v.modal_act("duck:deep");
    assert_eq!(v.tracks[music].chain.len(), slots, "a second run replaces");
    run(&mut v, "Multitrack > Duck Music Under Voice...");
    v.modal_act("duck:remove");
    assert!(v.tracks[music].chain.is_empty(), "{:?}", v.chosen);
}

#[test]
fn time_stretch_opens_the_properties_panel_for_one_clip() {
    let mut v = setup();
    let t = v.selected_track.unwrap();
    v.choose_clips(&[(t, 0)]);
    run(&mut v, "Clip > Stretch > Time Stretch...");
    assert!(v.dock.is_front("properties"), "{:?}", v.chosen);
}

#[test]
fn collecting_copies_the_audio_beside_the_session_and_uses_the_copies() {
    let dir = std::env::temp_dir().join(format!("aae-collect-{}", std::process::id()));
    let outside = dir.join("outside");
    let show = dir.join("show");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::create_dir_all(&show).unwrap();
    let src = outside.join("host.wav");
    std::fs::write(&src, b"audio").unwrap();
    let mut v = View::demo(Scene::Multitrack);
    v.clear_session();
    v.scene = Scene::Multitrack;
    let tone = vec![0.1f32; 96_000 * 2];
    let wave = aae_native_ui::waveedit::wave_data("host", &tone, 48_000, 2);
    v.pending_src = Some(MediaSrc::File(src.clone()));
    v.insert_audio(false, wave, Some((Audio::from(tone), 48_000)));
    v.save_to = Some(show.join("show.altaudio"));
    run(&mut v, "File > Collect Session Media");
    for _ in 0..500 {
        if !v.poll_collect() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let s = v.session_now().unwrap();
    assert_eq!(
        std::path::Path::new(&s.media[0].path),
        show.join("Audio").join("host.wav"),
        "{:?}",
        v.chosen
    );
    assert!(show.join("Audio").join("host.wav").is_file());
    assert!(src.is_file(), "the original stays");
    run(&mut v, "Edit > Undo");
    assert_eq!(
        std::path::Path::new(&v.session_now().unwrap().media[0].path),
        src
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn restore_from_backup_puts_the_picked_copy_back_and_opens_it() {
    let dir = std::env::temp_dir().join(format!("aae-restore-{}", std::process::id()));
    let backups = dir.join("Backups");
    std::fs::create_dir_all(&backups).unwrap();
    let target = dir.join("show.altaudio");
    std::fs::write(&target, b"now").unwrap();
    std::fs::write(backups.join("show 2026-10-19 093000.altaudio"), b"then").unwrap();
    let mut v = setup();
    v.save_to = Some(target.clone());
    v.session_source = Some((target.clone(), "show".into()));
    run(&mut v, "File > Restore From Backup...");
    v.restore_act("restore", "go");
    assert_eq!(std::fs::read(&target).unwrap(), b"then", "{:?}", v.chosen);
    assert_eq!(v.want_session.as_ref().map(|w| &w.0), Some(&target));
    // The replaced file is kept.
    assert_eq!(std::fs::read_dir(&backups).unwrap().count(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn phase_align_moves_the_lower_clip_into_line() {
    let mut v = View::demo(Scene::Multitrack);
    v.clear_session();
    v.scene = Scene::Multitrack;
    // The same noise on two tracks, the second one 480 frames (10 ms) late.
    let mut x = 1u32;
    let noise: Vec<f32> = (0..96_000)
        .map(|_| {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (x >> 16) as f32 / 65_536.0 - 0.5
        })
        .collect();
    let stereo: Vec<f32> = noise.iter().flat_map(|s| [*s, *s]).collect();
    for start in [1.0f32, 1.01] {
        run(&mut v, "Multitrack > Tracks > Add Track > Stereo Track");
        let wave = aae_native_ui::waveedit::wave_data("a", &stereo, 48_000, 2);
        let audio = Audio::from(stereo.clone());
        v.pending_src = Some(MediaSrc::Audio(audio.clone(), "a".into()));
        v.playhead = start;
        v.insert_audio(false, wave, Some((audio, 48_000)));
    }
    let tracks: Vec<usize> = (0..v.tracks.len())
        .filter(|i| !v.tracks[*i].clips.is_empty())
        .collect();
    assert_eq!(tracks.len(), 2, "{:?}", v.chosen);
    v.choose_clips(&[(tracks[0], 0), (tracks[1], 0)]);
    run(&mut v, "Clip > Phase Align");
    v.mics_wait();
    let start = v.tracks[tracks[1]].clips[0].start;
    assert!((start - 1.0).abs() < 0.000_1, "{start} {:?}", v.chosen);
    run(&mut v, "Edit > Undo");
    assert!((v.tracks[tracks[1]].clips[0].start - 1.01).abs() < 0.000_1);
}

#[test]
fn split_into_frequency_bands_makes_a_track_per_band() {
    let mut v = setup();
    let t = v.selected_track.unwrap();
    let before = v.tracks.len();
    v.choose_clips(&[(t, 0)]);
    run(&mut v, "Clip > Split into Frequency Bands...");
    v.bands_act("apply");
    assert_eq!(v.tracks.len(), before + 3, "{:?}", v.chosen);
    assert!(v.tracks[t].clips[0].muted);
    assert_eq!(v.tracks[t + 1].chain.len(), 2);
    run(&mut v, "Edit > Undo");
    assert_eq!(v.tracks.len(), before);
    assert!(!v.tracks[t].clips[0].muted);
}

#[test]
fn check_loudness_is_on_in_the_waveform_editor_with_a_file_open() {
    let mut v = View::demo(Scene::Multitrack);
    v.clear_session();
    let tone = vec![0.1f32; 96_000 * 2];
    let wave = aae_native_ui::waveedit::wave_data("b", &tone, 48_000, 2);
    v.add_file(wave);
    let open = v.wave.clone();
    v.open_audio(&open, Audio::from(tone), 48_000);
    v.scene = Scene::Waveform;
    let on = v.live_menus().iter().any(|m| {
        m.dropdown
            .rows
            .iter()
            .any(|r| r.label == "Check Loudness..." && !r.disabled)
    });
    assert!(on);
}

#[test]
fn analysis_measures_the_open_file_in_the_waveform_editor() {
    let mut v = View::demo(Scene::Multitrack);
    v.clear_session();
    let tone = vec![0.5f32; 96_000 * 2];
    let wave = aae_native_ui::waveedit::wave_data("b", &tone, 48_000, 2);
    v.add_file(wave);
    let open = v.wave.clone();
    v.open_audio(&open, Audio::from(tone), 48_000);
    v.scene = Scene::Waveform;
    let on = v
        .live_menus()
        .iter()
        .any(|m| m.label == "Analysis" && m.dropdown.rows.iter().any(|r| !r.disabled));
    assert!(on);
    run(&mut v, "Analysis > Amplitude Statistics...");
    for _ in 0..500 {
        if !v.modal_tick() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let peak = v.analysis_peak().expect("a report");
    assert!((peak + 6.02).abs() < 0.1, "{peak} {:?}", v.chosen);
}

#[test]
fn the_analysis_panel_measures_beside_the_editor_and_keeps_what_it_found() {
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Multitrack);
    v.clear_session();
    let tone = vec![0.5f32; 96_000 * 2];
    let wave = aae_native_ui::waveedit::wave_data("b", &tone, 48_000, 2);
    v.add_file(wave);
    let open = v.wave.clone();
    v.open_audio(&open, Audio::from(tone), 48_000);
    v.scene = Scene::Waveform;
    v.size = (w, h);
    v.choose("Window > Workspace > Clean Up", w, h);
    let press = |v: &mut View, act: &str| {
        let at = v.small_form("analysis", v.dock.rect(w, h, "analysis"));
        v.click(w, h, at.hits_of(act).unwrap().center());
        v.released();
    };
    press(&mut v, "tab:1");
    press(&mut v, "measure");
    assert!(v.modal.is_none(), "no box opens");
    for _ in 0..500 {
        if !v.modal_tick() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let of = |v: &View| match v.analysis_panel.as_ref().map(|m| &m.kind) {
        Some(aae_native_ui::modal::Kind::Analysis(a)) => (a.tab, a.report.is_some()),
        _ => (9, false),
    };
    assert_eq!(of(&v), (1, true), "{:?}", v.chosen);
    press(&mut v, "tab:0");
    assert_eq!(of(&v), (0, true));
    if let Ok(dir) = std::env::var("SHOT") {
        for (name, w, h) in [("clean-up", 1920, 1080), ("clean-up-small", 1366, 768)] {
            v.size = (w as f32, h as f32);
            let at = format!("{dir}/{name}.png");
            let rgba = aae_native_ui::render_view(w, h, 1.6, &v).to_rgba();
            let png = aae_native_ui::encode_png(w as u32, h as u32, &rgba);
            std::fs::write(at, png).unwrap();
        }
    }
}

#[test]
fn the_waveform_editor_fills_a_click_and_a_gap() {
    let mut v = View::demo(Scene::Multitrack);
    v.clear_session();
    // Two seconds of quiet noise with a click in it.
    let mut seed = 1u32;
    let mut tone = vec![0.0f32; 96_000 * 2];
    for s in &mut tone {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        *s = ((seed >> 16) as f32 / 65_536.0 - 0.5) * 0.004;
    }
    for f in 48_000..48_100 {
        tone[f * 2] = 0.9;
        tone[f * 2 + 1] = 0.9;
    }
    let wave = aae_native_ui::waveedit::wave_data("b", &tone, 48_000, 2);
    v.add_file(wave);
    let open = v.wave.clone();
    v.open_audio(&open, Audio::from(tone), 48_000);
    v.scene = Scene::Waveform;

    v.selection = Some((47_990.0, 48_110.0));
    v.choose("Effects > Fill Single Click", 1600.0, 900.0);
    assert_eq!(v.chosen.as_deref(), Some("Fill Single Click"));
    let doc = v.wave_doc.as_ref().unwrap();
    assert_eq!(doc.length(), 96_000);
    let peak = doc.render_all().iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(peak < 0.1, "{peak}");

    v.selection = Some((10_000.0, 20_000.0));
    v.choose("Effects > Fill with Room Tone", 1600.0, 900.0);
    assert_eq!(v.chosen.as_deref(), Some("Fill with Room Tone"));
    assert_eq!(v.wave_doc.as_ref().unwrap().length(), 96_000);
}

#[test]
fn the_waveform_editor_pastes_the_other_ways() {
    let mut v = View::demo(Scene::Multitrack);
    v.clear_session();
    let tone = vec![0.25f32; 96_000 * 2];
    let wave = aae_native_ui::waveedit::wave_data("b", &tone, 48_000, 2);
    v.add_file(wave);
    let open = v.wave.clone();
    v.open_audio(&open, Audio::from(tone), 48_000);
    v.scene = Scene::Waveform;
    let length = v.wave_doc.as_ref().unwrap().length();
    v.selection = Some((0.0, 4800.0));
    assert!(v.copy_selection());

    // Mix Paste lays the copy over what is there, so the file keeps its length.
    v.selection = None;
    v.playhead = 0.0;
    v.choose("Edit > Mix Paste...", 1600.0, 900.0);
    assert_eq!(v.dialog.as_deref(), Some("prompt:mix-paste"));
    assert!(v.wave_paste_answer("prompt:mix-paste", "-6"));
    assert_eq!(v.wave_doc.as_ref().unwrap().length(), length);
    assert_eq!(v.chosen.as_deref(), Some("Mix Paste"));

    // Paste to New File opens the copy by itself.
    let files = v.files.len();
    v.choose("Edit > Paste to New File", 1600.0, 900.0);
    assert_eq!(v.files.len(), files + 1);
    assert_eq!(v.wave_doc.as_ref().unwrap().length(), 4800);
}

#[test]
fn a_tracks_stereo_channels_swap() {
    let mut v = setup();
    run(&mut v, "Multitrack > Tracks > Swap Stereo Channels");
    assert_eq!(v.chosen.as_deref(), Some("Swap Stereo Channels"));
    run(&mut v, "Multitrack > Tracks > Split Stereo to Center Mono");
    assert_eq!(v.chosen.as_deref(), Some("Split Stereo to Center Mono"));
}

#[test]
fn next_and_previous_step_through_what_is_open() {
    let mut v = setup();
    let tone = vec![0.25f32; 96_000 * 2];
    let wave = aae_native_ui::waveedit::wave_data("b", &tone, 48_000, 2);
    v.add_file(wave);
    let open = v.wave.clone();
    v.open_audio(&open, Audio::from(tone), 48_000);
    v.scene = Scene::Multitrack;
    run(&mut v, "File > Next Session or File");
    assert_eq!(v.scene, Scene::Waveform);
    run(&mut v, "File > Previous Session or File");
    assert_eq!(v.scene, Scene::Multitrack);
}

#[test]
fn a_marker_key_in_the_waveform_editor_leaves_the_session_alone() {
    let mut v = setup();
    v.scene = Scene::Waveform;
    let before = v.master.markers.len();
    run(&mut v, "Edit > Markers > Add Cue Marker");
    assert_eq!(v.master.markers.len(), before);
}

#[test]
fn delete_in_the_waveform_editor_never_takes_a_session_clip() {
    let mut v = setup();
    let t = v.selected_track.unwrap();
    v.selected_clip = Some((t, 0));
    let clips = v.tracks[t].clips.len();
    v.scene = Scene::Waveform;
    v.selection = None;
    v.delete_selected();
    assert_eq!(v.tracks[t].clips.len(), clips);
}

#[test]
fn opening_a_file_keeps_the_sessions_undo_and_unsaved_changes() {
    let mut v = setup();
    assert!(v.session_dirty());
    let tone = vec![0.25f32; 96_000 * 2];
    let wave = aae_native_ui::waveedit::wave_data("b", &tone, 48_000, 2);
    v.add_file(wave);
    let open = v.wave.clone();
    v.open_audio(&open, Audio::from(tone), 48_000);
    assert_eq!(v.scene, Scene::Waveform);
    assert!(v.session_dirty(), "the session is still unsaved");
    // The file has a history of its own, empty so far.
    assert_eq!(v.undo(), None);

    // Closing asks about the session first, then about the changed file.
    v.selection = Some((0.0, 4800.0));
    v.delete_selected();
    v.choose("File > Exit", 1600.0, 900.0);
    assert!(!v.want_exit);
    assert!(v.dialog.as_deref().unwrap().starts_with("ask:close"));

    // Back in the session its edits can still be undone, and the file keeps its own.
    v.dialog = None;
    v.leaving = None;
    v.choose("View > Multitrack Editor", 1600.0, 900.0);
    let clips: usize = v.tracks.iter().map(|t| t.clips.len()).sum();
    assert!(v.undo().is_some());
    assert_ne!(v.tracks.iter().map(|t| t.clips.len()).sum::<usize>(), clips);
    let i = v.files.iter().position(|f| f.name == "b").unwrap();
    assert!(v.file_dirty(i));
    v.open_file(i);
    assert_eq!(v.undo().as_deref(), Some("Delete Selection"));
}

#[test]
fn opening_another_session_keeps_the_unsaved_changes_of_this_one() {
    let mut v = setup();
    assert!(v.session_dirty());
    v.want_session = Some(("other.altaudio".into(), false));
    assert!(v.take_wanted_session().is_some(), "nothing is lost");
    assert!(v.dialog.is_none());
}

#[test]
fn a_recent_file_moves_to_the_top_and_is_listed_once() {
    use aae_native_ui::recent::with_first;
    let list = vec!["C:\\a\\One.wav".to_string(), "C:\\a\\Two.wav".to_string()];
    let list = with_first(list, "c:/a/two.wav", 10);
    assert_eq!(list, ["c:/a/two.wav", "C:\\a\\One.wav"]);
    assert_eq!(with_first(list, "C:\\a\\Three.wav", 2).len(), 2);
}

#[test]
fn a_saved_workspace_can_be_left_returned_to_and_reset() {
    let mut view = View::empty();
    view.choose("Window > History", 1600.0, 900.0);
    let mine = view.dock.root.clone();
    view.save_workspace_as("Editing day");
    assert_eq!(view.dock.workspace, "user:Editing day");
    view.save_workspace_as("editing day");
    assert_eq!(view.workspaces.len(), 1, "one name, one workspace");
    view.choose("Window > Workspace > Mixing", 1600.0, 900.0);
    view.choose("Window > Workspace > Editing day", 1600.0, 900.0);
    assert_eq!(view.dock.root, mine);
    view.choose("Window > Markers", 1600.0, 900.0);
    view.choose("Window > Workspace > Reset Workspace", 1600.0, 900.0);
    assert_eq!(view.dock.root, mine);
    view.choose("Window > Workspace > Delete Workspace", 1600.0, 900.0);
    assert_eq!(view.dock.workspace, "default");
    assert!(view.workspaces.is_empty());
}

#[test]
fn repeat_last_command_remembers_effects_and_not_panels() {
    let mut view = View::empty();
    view.choose("Edit > Repeat Last Command", 1600.0, 900.0);
    assert_eq!(view.chosen.as_deref(), Some("Run an effect first."));
    view.choose("Effects > Voice Chain", 1600.0, 900.0);
    assert!(view.last_effect.is_none());
    view.choose("Effects > Fill Single Click", 1600.0, 900.0);
    assert_eq!(
        view.last_effect.as_deref(),
        Some("Effects > Fill Single Click")
    );
}

#[test]
fn a_wav_keeps_its_markers_through_the_waveform_editor() {
    use aae_native_ui::codecs::cue::{read_cues, write_cues, Cue};
    use aae_native_ui::shell::{ExportRequest, ExportWhat};
    let dir = std::env::temp_dir().join("aae-native-cues");
    std::fs::create_dir_all(&dir).unwrap();
    let (from, to) = (dir.join("from.wav"), dir.join("to.wav"));
    let mut req = ExportRequest {
        path: from.clone(),
        what: ExportWhat::Audio(Audio::from(vec![0.1f32; 96000])),
        rate: 48000,
        cues: Vec::new(),
    };
    aae_native_ui::media::write_export(&req).unwrap();
    write_cues(
        &from,
        &[Cue {
            position: 500,
            length: 100,
            label: "Intro".into(),
        }],
    )
    .unwrap();

    let mut doc = aae_native_ui::waveedit::WaveDoc::new("t", vec![0.1f32; 96000], 48000, 2);
    doc.set_cues(&[(500, 100, "Intro".into())]);
    req.path = to.clone();
    req.cues = doc.cues();
    aae_native_ui::media::write_export(&req).unwrap();
    assert_eq!(read_cues(&to), read_cues(&from));
}

#[test]
fn markers_can_be_added_to_an_open_file_and_undone() {
    let mut view = View::empty();
    let tone = vec![0.1f32; 96_000 * 2];
    view.add_file(aae_native_ui::waveedit::wave_data("take", &tone, 48_000, 2));
    let open = view.wave.clone();
    view.open_audio(&open, Audio::from(tone), 48_000);
    view.playhead = 0.5;
    view.choose("Edit > Markers > Add Cue Marker", 1600.0, 900.0);
    let cues = |v: &View| v.wave_doc.as_ref().unwrap().cues();
    assert_eq!(cues(&view), vec![(24000, 0, "Marker 1".to_string())]);
    view.choose("Edit > Undo", 1600.0, 900.0);
    assert!(cues(&view).is_empty());
}

#[test]
fn every_channel_and_pair_of_an_input_can_be_picked() {
    use aae_native_ui::sound::Devices;
    let devices = Devices {
        outputs: Vec::new(),
        inputs: vec![("USB Mixer 8".into(), 3)],
    };
    let all = devices.input_choices();
    assert_eq!(
        all,
        [
            "Mono: USB Mixer 8 1",
            "Mono: USB Mixer 8 2",
            "Mono: USB Mixer 8 3",
            "Stereo: USB Mixer 8 1-2"
        ]
    );
}

#[test]
fn the_audio_devices_page_lists_the_machines_devices() {
    fn list() -> aae_native_ui::sound::Devices {
        aae_native_ui::sound::Devices {
            outputs: vec!["Headphones".into()],
            inputs: vec![("Mic".into(), 1)],
        }
    }
    let mut v = setup();
    v.list_devices = Some(list);
    run(&mut v, "Edit > Settings > Audio Devices");
    let d = aae_native_ui::dialogs::dialog_for(v.scene, "Edit > Settings > Audio Devices").unwrap();
    let text = format!("{:?}", d.ops);
    assert!(text.contains("Headphones") && text.contains("Mono: Mic 1"));
}

#[test]
fn the_drive_manager_lists_a_folder_and_imports_what_is_double_pressed() {
    use aae_native_ui::drive_panel as panel;
    let dir = std::env::temp_dir().join("aae-native-drive");
    std::fs::create_dir_all(dir.join("Takes")).unwrap();
    std::fs::write(dir.join("intro.wav"), [0u8; 10]).unwrap();
    std::fs::write(dir.join("notes.txt"), "x").unwrap();
    let names =
        |d: &panel::Drive| -> Vec<String> { d.visible().iter().map(|i| i.name.clone()).collect() };
    let mut v = setup();
    v.drive.open(dir.clone());
    let found = panel::list(&dir, v.drive.audio_only);
    v.drive.listed(dir.clone(), found);
    assert_eq!(names(&v.drive), ["Takes", "intro.wav"]);
    v.drive.query = "INTRO".into();
    assert_eq!(names(&v.drive), ["intro.wav"]);
    v.drive.query.clear();

    // A folder that cannot be read leaves the one that is shown.
    let gone = dir.join("nothing");
    v.drive.listed(gone.clone(), panel::list(&gone, true));
    assert_eq!(v.drive.folder, dir);
    assert!(v.drive.error.is_some());

    v.show_panel("drive-manager");
    let rect = v.dock.rect(1600.0, 900.0, panel::ID);
    // Ctrl adds a row, and what is picked is kept in the folder's order.
    v.drive.press_row(1, false, false);
    v.drive.press_row(0, true, false);
    assert_eq!(v.drive.picked(), [dir.join("Takes"), dir.join("intro.wav")]);
    let words = v.small_form(panel::ID, rect).words();
    assert!(words.iter().any(|w| w == "intro.wav"), "{words:?}");
}

#[test]
fn a_double_press_on_a_clip_asks_for_its_file() {
    use aae_native_ui::multitrack::Hit;
    let mut v = setup();
    v.scene = Scene::Multitrack;
    let editor = aae_native_ui::shell::layout(1600.0, 900.0).editor;
    let tl = v.timeline();
    let found = (0..600)
        .flat_map(|y| (0..900).step_by(9).map(move |x| (x as f32, y as f32)))
        .map(|(x, y)| editor.min + egui::vec2(x, y))
        .find(|at| {
            matches!(
                aae_native_ui::multitrack::hit(editor, &v.tracks, &v.master.buses, tl, *at),
                Hit::Clip(..)
            )
        })
        .expect("a clip is in view");
    // Inside it, clear of the handles and the volume line: the window is asked to open its file.
    v.double_click(1600.0, 900.0, found + egui::vec2(40.0, 8.0));
    let asked = v.want_converted.clone().expect("the file is asked for");
    assert!(asked.extension().is_some_and(|e| e == "wav"), "{asked:?}");
}

#[test]
fn rows_dragged_out_of_the_drive_manager_are_dropped_where_the_pointer_lets_go() {
    use aae_native_ui::drive_panel as panel;
    let mut v = setup();
    v.drive.listed(
        "/x".into(),
        Ok(vec![panel::Item {
            name: "a.wav".into(),
            path: "/x/a.wav".into(),
            is_dir: false,
            size: 1,
            audio: true,
            modified: None,
        }]),
    );
    v.show_panel("drive-manager");
    let rect = v.dock.rect(1600.0, 900.0, panel::ID);
    let from = egui::pos2(rect.min.x + 60.0, rect.min.y + 24.0 + 3.0 + 78.0 + 10.0);
    v.click(1600.0, 900.0, from);
    assert_eq!(v.drive.picked().len(), 1);
    // Let go where it was pressed: nothing is dropped.
    assert_eq!(v.drive_dropped(1600.0, 900.0, from), None);
    v.click(1600.0, 900.0, from);
    let dropped = v.drive_dropped(1600.0, 900.0, egui::pos2(800.0, 300.0));
    assert_eq!(dropped.map(|d| d.len()), Some(1));
}
