// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Export Mixdown, Save Audio As and Save Selection As, from the dialog to the file on disk.
#![cfg(feature = "media")]

use std::path::{Path, PathBuf};

use aae_native_ui::codecs::probe;
use aae_native_ui::export::chapters::read_chapters;
use aae_native_ui::multitrack::{Levels, WAVE};
use aae_native_ui::shell::{Scene, View};

const W: f32 = 1600.0;
const H: f32 = 900.0;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("aae-export-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn tone(path: &Path, seconds: u32) {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for n in 0..48_000 * seconds {
        let x = (n as f32 * 0.05).sin() * 8_000.0;
        w.write_sample(x as i16).unwrap();
        w.write_sample(x as i16).unwrap();
    }
    w.finalize().unwrap();
}

/// The file's picture and its sound.
fn read(path: &Path) -> (aae_native_ui::waveform::WaveData, std::sync::Arc<Vec<f32>>) {
    let r = hound::WavReader::open(path).unwrap();
    let all = r
        .into_samples::<i16>()
        .map(|x| f32::from(x.unwrap()) / 32_768.0);
    let pcm = std::sync::Arc::new(all.collect::<Vec<_>>());
    (aae_native_ui::media::wave_data(path).unwrap(), pcm)
}

/// A session of one clip that plays `file`, from 1 s on.
fn view(dir: &Path, file: &Path) -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.settings_dir = Some(dir.to_path_buf());
    v.clear_session();
    v.files.clear();
    while v.tracks.is_empty() {
        v.add_track();
    }
    let (wave, pcm) = read(file);
    v.add_file(wave);
    let i = v.files.len() - 1;
    v.files[i].path = Some(file.to_path_buf());
    let open = v.wave.clone();
    v.open_audio(&open, pcm, 48_000);
    v.choose("View > Multitrack Editor", W, H);
    v.files[i].path = Some(file.to_path_buf());
    v.selected_track = Some(0);
    v.playhead = 1.0;
    v.pick_files(&[i]);
    v.context_act("insert:here", W, H);
    assert_eq!(v.tracks[0].clips.len(), 1, "{:?}", v.chosen);
    v
}

/// Waits for the dialog's work.
fn work(v: &mut View) {
    for _ in 0..4000 {
        if !v.modal_tick() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("the work did not end");
}

fn words(v: &View) -> String {
    let p = v.modal_placed(W, H).expect("a dialog");
    p.body.words().join(" | ")
}

fn feet(v: &View) -> Vec<String> {
    let p = v.modal_placed(W, H).expect("a dialog");
    p.feet.buttons().into_iter().map(|b| b.0).collect()
}

/// A folder with a two second file, and a session that plays it from 1 s.
fn setup(name: &str) -> (Folder, View) {
    let dir = Folder::new(name);
    let file = dir.0.join("tone.wav");
    tone(&file, 2);
    let mut v = view(&dir.0, &file);
    v.name = "Episode 1".into();
    (dir, v)
}

fn shot(v: &View, name: &str) {
    if let Ok(to) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(Path::new(&to).join(format!("{name}.png")), png).unwrap();
    }
}

fn open(v: &mut View, path: &str, dir: &Path) {
    v.choose(path, W, H);
    assert!(v.modal.is_some(), "{path}: {:?}", v.chosen);
    v.export_folder(dir);
}

#[test]
fn a_mix_is_written_in_the_format_and_sample_type_that_were_picked() {
    let (dir, mut v) = setup("format");
    open(&mut v, "File > Export > Session Mixdown...", &dir.0);
    assert!(words(&v).contains("48000 Hz, stereo"), "{}", words(&v));
    // MP3, mono, 96 kbps.
    v.modal_act("format:2");
    v.modal_act("sub:type");
    assert!(words(&v).contains("no bit depth"), "{}", words(&v));
    v.modal_act("channels:1");
    v.modal_act("rate:6");
    shot(&v, "export-type");
    v.modal_act("sub");
    v.modal_act("sub:settings");
    assert!(words(&v).contains("192 kbps (common)"), "{}", words(&v));
    v.modal_act("kbps:4");
    v.modal_act("sub");
    let said = words(&v);
    for part in ["44100 Hz, mono", "MP3, 96 kbps, constant", "About 36 KB"] {
        assert!(said.contains(part), "{said}");
    }
    v.modal_act("write");
    work(&mut v);
    let out = dir.0.join("Episode 1.mp3");
    assert!(v.modal.is_none(), "{}", words(&v));
    let said = v.chosen.clone().unwrap();
    assert!(said.starts_with("Exported Episode 1.mp3."), "{said}");
    assert!(said.contains("Checked: it opens"), "{said}");
    let info = probe(&out).unwrap();
    assert_eq!((info.sample_rate, info.channels), (44_100, 1));
    // Three seconds at 96 kbps is 36 KB.
    let size = std::fs::metadata(&out).unwrap().len();
    assert!((33_000..42_000).contains(&size), "{size}");
    // A lossless file at another rate is as long as it should be, to the sample.
    open(&mut v, "File > Export > Session Mixdown...", &dir.0);
    v.modal_act("format:0");
    for rate in ["rate:6", "rate:4", "rate:9"] {
        v.modal_act(rate);
        v.modal_act("write");
        if feet(&v)[0] == "Replace" {
            v.modal_act("replace");
        }
        work(&mut v);
        let said = v.chosen.clone().unwrap();
        assert!(said.contains("Checked: it opens"), "{rate}: {said}");
        open(&mut v, "File > Export > Session Mixdown...", &dir.0);
    }
    v.modal_act("rate:0");
    v.modal_act("format:2");
    v.modal_act("write");
    v.modal_act("replace");
    work(&mut v);
    // The next export starts from the same choices, and a WAV keeps its own.
    open(&mut v, "File > Export > Session Mixdown...", &dir.0);
    assert!(words(&v).contains("MP3, 96 kbps"), "{}", words(&v));
    v.modal_act("format:0");
    assert!(words(&v).contains("48000 Hz, stereo"), "{}", words(&v));
    v.modal_act("format:2");
    assert!(words(&v).contains("MP3, 96 kbps"), "{}", words(&v));
}

#[test]
fn a_file_that_is_there_is_replaced_only_when_asked() {
    let (dir, mut v) = setup("replace");
    let out = dir.0.join("Episode 1.wav");
    std::fs::write(&out, b"mine").unwrap();
    open(&mut v, "File > Export > Session Mixdown...", &dir.0);
    v.modal_act("write");
    assert!(words(&v).contains("already exists"), "{}", words(&v));
    assert_eq!(feet(&v), ["Replace", "Cancel"]);
    v.modal_act("keep");
    assert_eq!(std::fs::read(&out).unwrap(), b"mine");
    assert_eq!(feet(&v), ["Export", "Cancel"]);
    v.modal_act("write");
    v.modal_act("replace");
    work(&mut v);
    let info = probe(&out).unwrap();
    assert_eq!(info.length, 3 * 48_000);
    // Nothing else is left behind.
    let odd = |e: &std::fs::DirEntry| e.file_name().to_string_lossy().contains("saving");
    assert!(!std::fs::read_dir(&dir.0)
        .unwrap()
        .flatten()
        .any(|e| odd(&e)));
}

#[test]
fn a_time_selection_or_the_picked_clips_are_mixed_alone() {
    let (dir, mut v) = setup("part");
    v.choose("File > Export > Time Selection...", W, H);
    assert!(v.modal.is_none());
    v.mt_selection = Some((1.5, 2.0));
    open(&mut v, "File > Export > Time Selection...", &dir.0);
    v.modal_act("write");
    work(&mut v);
    let info = probe(&dir.0.join("Episode 1 Selection.wav")).unwrap();
    assert_eq!(info.length, 24_000);
    v.selected_clip = None;
    v.choose("File > Export > Selected Clips...", W, H);
    assert!(v.modal.is_none(), "no clip is picked");
    v.selected_clip = Some((0, 0));
    open(&mut v, "File > Export > Selected Clips...", &dir.0);
    v.modal_act("write");
    work(&mut v);
    let info = probe(&dir.0.join("Episode 1 Clips.wav")).unwrap();
    assert_eq!(info.length, 2 * 48_000);
}

#[test]
fn a_mix_is_scanned_and_brought_to_a_loudness() {
    let (dir, mut v) = setup("loud");
    open(&mut v, "File > Export > Session Mixdown...", &dir.0);
    v.modal_act("scan");
    work(&mut v);
    assert!(words(&v).contains("Exports as mixed"), "{}", words(&v));
    v.modal_act("normalize");
    assert!(
        !words(&v).contains("Exports as mixed"),
        "an old scan is not shown for another target"
    );
    v.modal_act("target:0");
    v.modal_act("scan");
    work(&mut v);
    assert!(words(&v).contains("lands at"), "{}", words(&v));
    shot(&v, "export");
    v.modal_act("write");
    work(&mut v);
    let said = v.chosen.clone().unwrap();
    assert!(said.contains("Brought to -16 LUFS"), "{said}");
    // What was written measures what it says.
    open(&mut v, "File > Export > Session Mixdown...", &dir.0);
    assert!(words(&v).contains("Podcast, stereo"), "{}", words(&v));
}

#[test]
fn chapters_and_markers_go_into_the_file() {
    let (dir, mut v) = setup("chapters");
    for (at, what) in [(0.0, "Add Chapter Marker"), (2.0, "Add Chapter Marker")] {
        v.playhead = at;
        v.choose(&format!("Edit > Markers > {what}"), W, H);
    }
    open(&mut v, "File > Export > Session Mixdown...", &dir.0);
    v.modal_act("format:2");
    v.modal_act("add");
    v.modal_act("write");
    work(&mut v);
    let said = v.chosen.clone().unwrap();
    assert!(said.contains("2 chapters added."), "{said}");
    assert!(said.contains("added it to the Files panel"), "{said}");
    let out = dir.0.join("Episode 1.mp3");
    assert_eq!(v.want_added, std::slice::from_ref(&out));
    let found = read_chapters(&out);
    assert_eq!(found.len(), 2);
    assert_eq!(found[1].start_ms, 2000);
}

#[test]
fn the_open_file_is_saved_as_a_copy_with_its_voice_chain_in_it() {
    let (dir, mut v) = setup("save-as");
    v.open_file(0);
    assert_eq!(v.scene, Scene::Waveform);
    v.choose("File > Save Audio As...", W, H);
    // It starts beside the open file, and never writes over that.
    let shown = v.modal_placed(W, H).unwrap().body;
    assert_eq!(shown.field_text("words:name"), "tone");
    assert_eq!(
        shown.field_text("words:folder"),
        dir.0.display().to_string()
    );
    v.modal_act("write");
    assert!(words(&v).contains("That is the open file"), "{}", words(&v));
    v.modal_act("close");
    v.choose("Effects > EQ and Filters > Hum Cut", W, H);
    assert_eq!(v.wave_chain_now().0.len(), 1);
    v.set_levels(
        WAVE,
        Levels {
            input_db: -6.0,
            output_db: 0.0,
            mix: 1.0,
            on: true,
            after: false,
        },
    );
    v.choose("File > Save Audio As...", W, H);
    v.modal_typed("words:name", "copy");
    v.modal_act("write");
    work(&mut v);
    work(&mut v);
    assert!(v.modal.is_none(), "{}", words(&v));
    let peak = |p: &Path| {
        let r = hound::WavReader::open(p).unwrap();
        let spec = r.spec();
        match spec.sample_format {
            hound::SampleFormat::Float => r
                .into_samples::<f32>()
                .map(|x| x.unwrap().abs())
                .fold(0.0, f32::max),
            hound::SampleFormat::Int => {
                let full = (1i64 << (spec.bits_per_sample - 1)) as f32;
                r.into_samples::<i32>()
                    .map(|x| x.unwrap() as f32 / full)
                    .fold(0.0, f32::max)
            }
        }
    };
    let (was, now) = (peak(&dir.0.join("tone.wav")), peak(&dir.0.join("copy.wav")));
    assert!((now / was - 0.5).abs() < 0.05, "{was} {now}");
    assert!(v.wave_chain_now().0.is_empty(), "it is in the file now");
    // The editor goes on with the copy.
    let front = v.files.iter().find(|f| f.live).unwrap();
    assert_eq!(front.path, Some(dir.0.join("copy.wav")));
}

#[test]
fn a_selection_of_the_open_file_is_saved_on_its_own() {
    let (dir, mut v) = setup("selection");
    v.open_file(0);
    v.selection = None;
    v.choose("File > Save Selection As...", W, H);
    assert!(v.modal.is_none());
    v.selection = Some((1000.0, 25_000.0));
    open(&mut v, "File > Save Selection As...", &dir.0);
    v.modal_act("format:1");
    v.modal_act("write");
    work(&mut v);
    let out = dir.0.join("tone Selection.flac");
    assert_eq!(probe(&out).unwrap().length, 24_000, "{:?}", v.chosen);
    let front = v.files.iter().find(|f| f.live).unwrap();
    assert_eq!(front.path, Some(dir.0.join("tone.wav")));
}

fn press(v: &mut View, label: &str) {
    let p = v.modal_placed(W, H).expect("a dialog");
    let mut all = p.body.buttons();
    all.extend(p.feet.buttons());
    let act = all.iter().find(|b| b.0 == label).map(|b| b.1.clone());
    let act = act.unwrap_or_else(|| panic!("no {label} in {all:?}"));
    v.modal_act(&act);
}

#[test]
fn a_package_holds_the_checked_episode_and_the_files_for_a_host() {
    let (dir, mut v) = setup("package");
    v.playhead = 0.0;
    v.choose("Edit > Markers > Add Chapter Marker", W, H);
    v.playhead = 2.0;
    v.choose("Edit > Markers > Add Chapter Marker", W, H);
    open(&mut v, "File > Publish Package...", &dir.0);
    shot(&v, "publish");
    v.modal_typed("words:title", "");
    assert!(words(&v).contains("needs a title"), "{}", words(&v));
    assert!(!feet(&v).contains(&"Make Package".to_string()));
    v.modal_typed("words:title", "Ep 7: The Caf\u{e9}");
    // The description takes more than one line.
    v.small.typing = Some(("modal", "area:description".into(), String::new(), true));
    v.type_text("One");
    assert!(v.newline());
    v.type_text("Two");
    v.small_commit();
    v.modal_typed("words:season", "2");
    v.modal_typed("words:number", "7");
    press(&mut v, "Make Package");
    work(&mut v);
    let said = v.chosen.clone().unwrap();
    assert!(v.modal.is_none(), "{}", words(&v));
    assert!(said.contains("2 chapters added."), "{said}");
    assert!(said.contains("Brought to -16 LUFS"), "{said}");
    assert!(said.contains("Checked: it opens"), "{said}");
    let own = dir.0.join("Ep-7-The-Cafe");
    let mp3 = own.join("Ep-7-The-Cafe.mp3");
    assert_eq!(read_chapters(&mp3).len(), 2);
    let info = std::fs::read_to_string(own.join("episode.json")).unwrap();
    assert!(info.contains("One\\nTwo"), "{info}");
    assert!(own.join("chapters.json").is_file());
    // The same episode again is asked about first.
    open(&mut v, "File > Publish Package...", &dir.0);
    v.modal_typed("words:title", "Ep 7: The Cafe");
    press(&mut v, "Make Package");
    assert!(words(&v).contains("already has"), "{}", words(&v));
    press(&mut v, "Replace");
    work(&mut v);
    assert!(v.modal.is_none());
}

#[test]
fn check_loudness_measures_against_each_target_and_moves_the_master() {
    let (_dir, mut v) = setup("check");
    v.choose("File > Check Loudness...", W, H);
    work(&mut v);
    let shown = words(&v);
    shot(&v, "loudness");
    assert!(shown.contains("the whole session"), "{shown}");
    assert!(shown.contains("LU from -16"), "{shown}");
    let was = v.loudness_box().unwrap().report.clone().unwrap().integrated;
    // The Master takes it to the target, and the mix is measured again.
    let raise = feet(&v)
        .into_iter()
        .find(|l| l.contains("Master"))
        .expect("a gain");
    press(&mut v, &raise);
    work(&mut v);
    let now = v.loudness_box().unwrap().report.clone().unwrap().integrated;
    assert!((now + 16.0).abs() < 0.2, "{was} -> {now}");
    assert_eq!(
        v.history.snapshot().undo_label.as_deref(),
        Some("Master Volume")
    );
    // Europe's broadcast target, then the audiobook rules.
    v.modal_act("target:3");
    v.modal_act("region:2");
    assert!(words(&v).contains("LU from -23"), "{}", words(&v));
    v.modal_act("target:5");
    assert!(words(&v).contains("Noise floor"), "{}", words(&v));
    shot(&v, "loudness-acx");
    v.modal_act("close");
    // Remembered, and a time selection is measured alone.
    v.mt_selection = Some((1.0, 2.5));
    v.choose("File > Check Loudness...", W, H);
    work(&mut v);
    assert!(words(&v).contains("the time selection"), "{}", words(&v));
    assert!(words(&v).contains("Noise floor"), "{}", words(&v));
}

#[test]
fn stems_and_playlist_ranges_are_written_as_files_of_their_own() {
    let (dir, mut v) = setup("many");
    let out = dir.0.join("out");
    std::fs::create_dir_all(&out).unwrap();
    v.tracks[0].name = "Host: A".into();
    v.export_stems(&out);
    work(&mut v);
    let stem = out.join("Episode 1 - 01 Host A.wav");
    assert_eq!(probe(&stem).unwrap().length, 3 * 48_000);
    assert!(v.notice.is_some(), "{:?}", v.chosen);
    // Again: the ones that are there are asked about.
    std::fs::write(&stem, b"mine").unwrap();
    v.export_stems(&out);
    assert!(words(&v).contains("1 of these files"), "{}", words(&v));
    press(&mut v, "Cancel");
    assert_eq!(std::fs::read(&stem).unwrap(), b"mine");
    v.export_stems(&out);
    press(&mut v, "Replace");
    work(&mut v);
    assert_eq!(probe(&stem).unwrap().length, 3 * 48_000);
    // Two ranges of the playlist, as FLAC, the last format that was picked.
    for span in [(1.0, 1.5), (2.0, 3.0)] {
        v.mt_selection = Some(span);
        v.choose("Edit > Markers > Add Range Marker", W, H);
    }
    v.master.playlist = v.master.markers.iter().map(|m| m.id.clone()).collect();
    v.save_value(
        "export.mixdown",
        serde_json::json!({ "format": { "kind": "flac" } }),
    );
    v.export_playlist(&out);
    work(&mut v);
    let said = v.chosen.clone().unwrap();
    assert!(said.starts_with("Exported 2 files as FLAC"), "{said}");
    let lengths: Vec<u64> = std::fs::read_dir(&out)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "flac"))
        .map(|p| probe(&p).unwrap().length)
        .collect();
    assert_eq!(lengths.iter().sum::<u64>(), 72_000, "{lengths:?}");
    shot(&v, "notice");
    // A press on the notice goes no further, and its button closes it.
    v.click(W, H, egui::pos2(W / 2.0, H / 2.0 - 20.0));
    assert!(v.notice.is_some());
    v.click(W, H, egui::pos2(W / 2.0 + 280.0, H / 2.0 + 48.0));
    assert!(v.notice.is_none());
}

#[test]
fn the_box_after_an_export_can_be_switched_off() {
    let dir = Folder::new("no-box");
    let file = dir.0.join("tone.wav");
    tone(&file, 1);
    let mut v = view(&dir.0, &file);
    v.say_center("Exported a.wav.".into(), Some(&file));
    assert!(v.notice.take().is_some());
    v.save_value(
        "app.settings",
        serde_json::json!({ "revealAfterExport": false }),
    );
    v.say_center("Exported a.wav.".into(), Some(&file));
    assert!(v.notice.is_none());
    assert_eq!(v.chosen.as_deref(), Some("Exported a.wav."));
    // What went wrong is still said.
    v.say_wrong("Could not write a.wav.".into());
    assert!(v.notice.is_some());
}
