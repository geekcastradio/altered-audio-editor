// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! File > Publish Package in the native window (feature `media`).
#![cfg(feature = "media")]

use aae_native_ui::export::encode::FormatKind;
use aae_native_ui::multitrack::{DemoMarker, MarkKind};
use aae_native_ui::package::{self, Level, PublishRequest};
use aae_native_ui::publish::{EpisodeInfo, EpisodeType};
use aae_native_ui::sound::Source;

fn tone(rate: u32, seconds: f32, level: f32) -> Vec<f32> {
    (0..(rate as f32 * seconds) as usize)
        .flat_map(|i| {
            let v = level * (i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin();
            [v, v]
        })
        .collect()
}

fn episode(title: &str) -> EpisodeInfo {
    EpisodeInfo {
        title: title.into(),
        description: "A test episode.".into(),
        season: Some(2.0),
        episode: Some(7.0),
        kind: EpisodeType::Full,
        explicit: false,
    }
}

#[test]
fn slugs_are_plain_letters_digits_and_single_dashes() {
    assert_eq!(
        package::slug_of("Ep 12: Café Déjà Vu!"),
        "Ep-12-Cafe-Deja-Vu"
    );
    assert_eq!(package::slug_of("  ---  "), "episode");
    assert_eq!(package::slug_of(""), "episode");
    let long = "a".repeat(100);
    assert_eq!(package::slug_of(&long).len(), 80);
}

#[test]
fn a_package_holds_the_checked_episode_with_its_chapters_and_the_host_files() {
    let rate = 48_000u32;
    let pcm = tone(rate, 6.0, 0.1);
    let frames = (pcm.len() / 2) as u64;
    let sources = vec![Source::plain(pcm.into(), 0, 0, frames, 1.0)];
    let dir = std::env::temp_dir().join(format!("aae-package-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let marker = |id: &str, name: &str, kind, at| DemoMarker {
        id: id.into(),
        name: name.into(),
        kind,
        position: at,
        duration: 0.0,
        colour: None,
        clip: String::new(),
    };
    let req = PublishRequest {
        episode: episode("Ep 7: The Cafe"),
        folder: dir.clone(),
        kind: FormatKind::Mp3,
        mp3_kbps: 128,
        mp3_variable: false,
        level: Some(Level {
            lufs: -16.0,
            peak: -1.0,
        }),
        sample_rate: None,
        channels: None,
        replace: false,
        sources,
        rate,
        markers: vec![
            marker("a", "Intro", MarkKind::Chapter, 0.0),
            marker("b", "Main", MarkKind::Chapter, 3.0),
            marker("c", "Cue", MarkKind::Cue, 4.0),
        ],
    };
    let note = package::make(&req).unwrap();
    assert!(note.contains("2 chapters added"), "{note}");
    assert!(note.contains("Checked: it opens"), "{note}");
    let folder = dir.join("Ep-7-The-Cafe");
    let mp3 = folder.join("Ep-7-The-Cafe.mp3");
    assert!(mp3.is_file());
    // The chapters are in the file and the file is the length of the mix.
    let chapters = aae_native_ui::export::chapters::read_chapters(&mp3);
    assert_eq!(chapters.len(), 2);
    assert_eq!(chapters[1].title, "Main");
    let names: Vec<String> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(names.iter().any(|n| n == "chapters.json"), "{names:?}");
    assert!(names.iter().any(|n| n == "episode.json"), "{names:?}");
    // Loudness: the file is near the target.
    let back = aae_native_ui::sound::decode(&mp3, rate).unwrap();
    let frames_back = back.frames();
    let (lufs, _) = package::measure(&[Source::plain(back, 0, 0, frames_back, 1.0)], rate).unwrap();
    assert!(
        (lufs + 16.0).abs() < 1.5,
        "the file is near the target: {lufs}"
    );
    // Nothing is written over a package that is there unless the person said to replace it.
    let again = package::make(&req).unwrap_err();
    assert!(again.contains("choose Replace"), "{again}");
    let mut replace = PublishRequest {
        replace: true,
        channels: Some(1),
        sample_rate: Some(22_050),
        ..req
    };
    replace.level = None;
    let note = package::make(&replace).unwrap();
    assert!(note.contains("Checked: it opens"), "{note}");
    // Mono at 22.05 kHz, as asked.
    let info = aae_native_ui::codecs::probe(&mp3).unwrap();
    assert_eq!((info.channels, info.sample_rate), (1, 22_050), "{info:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_gain_brings_the_mix_to_the_target_but_holds_the_peak_under_its_limit() {
    let level = Level {
        lufs: -16.0,
        peak: -1.0,
    };
    // Quiet mix, room to spare: raised by the full 6 dB.
    let g = package::gain_for(-22.0, -12.0, level);
    assert!((20.0 * g.log10() - 6.0).abs() < 1e-3);
    // Peaks near the limit: held back to the 1 dB of room.
    let g = package::gain_for(-22.0, -2.0, level);
    assert!((20.0 * g.log10() - 1.0).abs() < 1e-3);
    // Silence is left alone.
    assert_eq!(
        package::gain_for(f64::NEG_INFINITY, f64::NEG_INFINITY, level),
        1.0
    );
}

#[test]
fn the_publish_package_dialog_reads_its_boxes_and_lists_into_a_request() {
    use aae_native_ui::dialogs::{dialog_for, Op};
    use aae_native_ui::shell::{layout, Scene, View};
    struct Out;
    impl aae_native_ui::sound::Sink for Out {
        fn rate(&self) -> u32 {
            48_000
        }
        fn play(&mut self, _: Vec<Source>, _: u64) {}
        fn stop(&mut self) {}
        fn position(&self) -> Option<u64> {
            None
        }
    }
    let (w, h) = (1600.0, 900.0);
    let l = layout(w, h);
    let mut v = View::demo(Scene::Multitrack);
    v.sink = Some(Box::new(Out));
    let wave = aae_native_ui::media_less_wave("a.wav", 48_000, 48_000 * 3);
    let at = egui::pos2(
        l.editor.min.x + 214.0 + 46.875,
        l.editor.min.y + 96.0 + 96.0 + 40.0,
    );
    assert!(v.drop_audio(
        w,
        h,
        at,
        wave,
        Some((std::sync::Arc::new(tone(48_000, 3.0, 0.2)).into(), 48_000))
    ));
    v.choose("File > Publish Package...", w, h);
    let key = "File > Publish Package...";
    assert_eq!(v.dialog.as_deref(), Some(key));
    let d = dialog_for(v.scene, key).unwrap();
    // The title starts as the session's name.
    let boxes: Vec<(f32, f32)> = d
        .ops
        .iter()
        .filter_map(|o| match o {
            Op::Text {
                input: true,
                boxx,
                x,
                y,
                h,
                ..
            } => Some((if *boxx > 0.0 { *boxx } else { *x } + 20.0, y + h / 2.0)),
            _ => None,
        })
        .collect();
    assert_eq!(
        boxes.len(),
        5,
        "title, description, season, episode, folder"
    );
    // Make Package is off until a folder is typed; then the press makes a request.
    let press = |v: &mut View, label: &str| {
        let d = dialog_for(v.scene, key).unwrap();
        let live = aae_native_ui::dialogs::live(key, d, &v.dialog_texts);
        let at = live.ops.iter().find_map(|o| match o {
            Op::Button {
                x,
                y,
                w,
                h,
                label: l,
                off: false,
                ..
            } if l == label => Some(egui::pos2(x + w / 2.0, y + h / 2.0)),
            _ => None,
        });
        if let Some(at) = at {
            v.click(1600.0, 900.0, at);
            true
        } else {
            false
        }
    };
    assert!(!press(&mut v, "Make Package"), "off without a folder");
    v.click(w, h, egui::pos2(boxes[4].0, boxes[4].1));
    v.type_text("/tmp/episodes");
    v.click(w, h, egui::pos2(boxes[2].0, boxes[2].1));
    v.type_text("3");
    assert!(press(&mut v, "Make Package"));
    let req = v.publish.take().expect("a request");
    assert_eq!(req.episode.title, v.name);
    assert_eq!(req.episode.season, Some(3.0));
    assert_eq!(req.folder, std::path::PathBuf::from("/tmp/episodes"));
    assert_eq!(req.kind, FormatKind::Mp3);
    assert_eq!(req.mp3_kbps, 128);
    assert_eq!(
        req.level,
        Some(Level {
            lufs: -16.0,
            peak: -1.0
        })
    );
    assert!(v.dialog.is_none());

    // The same title and folder again: the person is asked before it is replaced.
    let folder = std::env::temp_dir().join(format!("aae-publish-ask-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let slug = package::slug_of(&v.name);
    std::fs::create_dir_all(folder.join(&slug)).unwrap();
    std::fs::write(folder.join(&slug).join(format!("{slug}.mp3")), b"old").unwrap();
    v.choose(key, w, h);
    v.click(w, h, egui::pos2(boxes[4].0, boxes[4].1));
    v.type_text(&folder.display().to_string());
    // The description box takes new lines.
    v.click(w, h, egui::pos2(boxes[1].0, boxes[1].1));
    v.type_text("One");
    v.newline();
    v.type_text("Two");
    assert!(press(&mut v, "Make Package"));
    assert!(v.publish.is_none(), "not until the answer");
    let ask = format!("ask:replace:{slug}.mp3");
    assert_eq!(v.dialog.as_deref(), Some(ask.as_str()));
    let asked = dialog_for(v.scene, &ask).unwrap();
    let button = |label: &str| {
        asked.ops.iter().find_map(|o| match o {
            Op::Button {
                x,
                y,
                w,
                h,
                label: l,
                ..
            } if l == label => Some(egui::pos2(x + w / 2.0, y + h / 2.0)),
            _ => None,
        })
    };
    v.click(w, h, button("Replace").unwrap());
    let req = v.publish.take().expect("a request after Replace");
    assert!(req.replace);
    assert_eq!(req.episode.description, "One\nTwo");
    // Cancel leaves everything as it was.
    v.choose(key, w, h);
    v.click(w, h, egui::pos2(boxes[4].0, boxes[4].1));
    v.type_text(&folder.display().to_string());
    assert!(press(&mut v, "Make Package"));
    v.click(w, h, button("Cancel").unwrap());
    assert!(v.publish.is_none() && v.dialog.is_none());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_markers_and_chapters_dialog_previews_each_format_and_saves_its_text() {
    use aae_native_ui::chapters_export as ce;
    use aae_native_ui::dialogs::{dialog_for, Op};
    use aae_native_ui::shell::{Scene, View};
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Multitrack);
    // Nothing to export without markers.
    v.choose(ce::KEY, w, h);
    assert!(v.dialog.is_none());
    v.playhead = 0.0;
    v.choose("Edit > Markers > Add Chapter Marker", w, h);
    v.playhead = 40.0;
    v.choose("Edit > Markers > Add Chapter Marker", w, h);
    v.playhead = 75.0;
    v.choose("Edit > Markers > Add Cue Marker", w, h);
    v.choose(ce::KEY, w, h);
    assert_eq!(v.dialog.as_deref(), Some(ce::KEY));
    let lines = |v: &View| -> Vec<String> {
        dialog_for(v.scene, ce::KEY)
            .unwrap()
            .ops
            .iter()
            .filter_map(|o| match o {
                Op::Text {
                    text, mono: true, ..
                } => Some(text.clone()),
                _ => None,
            })
            .collect()
    };
    // Chapter markers only, as a timestamp list.
    assert_eq!(lines(&v), ["0:00 Chapter 1", "0:40 Chapter 2"]);
    // Every marker adds the cue; the radio buttons are the dump's.
    let (arrow, only, all) = ce::field_ops();
    v.dialog_fields.insert(only, 0.0);
    v.dialog_fields.insert(all, 1.0);
    v.refresh_chapters_dialog();
    assert_eq!(lines(&v).len(), 3);
    // The CSV format has its header row and the JSON format is the podcast chapters file.
    v.dialog_fields.insert(arrow, 1.0);
    v.refresh_chapters_dialog();
    assert!(lines(&v)[0].contains(','), "{:?}", lines(&v));
    v.dialog_fields.insert(arrow, 2.0);
    v.refresh_chapters_dialog();
    assert!(lines(&v).concat().contains("chapters"), "{:?}", lines(&v));
    // Save... hands the window the text, named for the session and the kind of file.
    let d = dialog_for(v.scene, ce::KEY).unwrap();
    let save = d
        .ops
        .iter()
        .find_map(|o| match o {
            Op::Button {
                x,
                y,
                w,
                h,
                label,
                off: false,
                ..
            } if label == "Save..." => Some(egui::pos2(x + w / 2.0, y + h / 2.0)),
            _ => None,
        })
        .expect("Save is on");
    v.click(w, h, save);
    let t = v.want_save_text.take().expect("a text to save");
    assert_eq!(t.ext, "json");
    assert!(t.name.ends_with(" chapters"), "{}", t.name);
    assert!(t.content.contains("\"version\""), "{}", t.content);
    v.finished_save_text(Ok(std::path::PathBuf::from("/tmp/x.json")));
    assert!(v.dialog.is_none());
}
