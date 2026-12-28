// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Other programs' sessions: Edit Lists writes them and Import Session reads them back, and a file
//! that cannot be found is listed and linked to where it is now.
#![cfg(feature = "media")]

use std::path::{Path, PathBuf};

use aae_native_ui::open_others::{import, import_to_file, is_project};
use aae_native_ui::shell::{Scene, View};

const W: f32 = 1600.0;
const H: f32 = 900.0;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("aae-others-{name}-{}", std::process::id()));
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

fn work(v: &mut View) {
    for _ in 0..2000 {
        if !v.modal_tick() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("it never ended");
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

#[test]
fn edit_lists_are_written_and_read_back() {
    let dir = Folder::new("lists");
    let file = dir.0.join("Host.wav");
    tone(&file, 3);
    let mut v = view(&dir.0, &file);
    v.name = "Episode".into();
    let path = "File > Export > Edit Lists (EDL, XML, AAF, DAWproject)...";
    v.choose(path, W, H);
    if let Ok(to) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, &v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(Path::new(&to).join("edit-lists.png"), png).unwrap();
    }
    for (n, ext) in [(2, "otio"), (3, "xml"), (4, "fcpxml")] {
        v.modal_act(&format!("kind:{n}"));
        press(&mut v, "Choose Folder and Export...");
        assert!(std::mem::take(&mut v.want_edit_folder));
        let out = dir.0.join(ext);
        std::fs::create_dir_all(&out).unwrap();
        v.write_edit_lists(&out);
        work(&mut v);
        let words = v.modal_placed(W, H).unwrap().body.words().join("|");
        assert!(words.contains("Wrote 1 file:"), "{words}");
        let made = out.join(format!("Episode.{ext}"));
        let there: Vec<_> = std::fs::read_dir(&out)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .collect();
        assert!(made.exists(), "{there:?}");
        assert!(is_project(&made));
        let (s, said) = import(&made).unwrap();
        assert!(said.starts_with("Imported "), "{said}");
        let clips: Vec<_> = s.tracks.iter().flat_map(|t| &t.clips).collect();
        assert!(!clips.is_empty(), "{ext}: {said}");
        let at = clips[0].start as f64 / f64::from(s.sample_rate);
        assert!((at - 1.0).abs() < 0.05, "{ext}: {at}");
        // As the window opens it: a new session of its own.
        let (kept, _) = import_to_file(&made).unwrap();
        let l = aae_native_ui::model::load(&kept).unwrap();
        assert_eq!(l.name, "Episode");
        assert_eq!(l.media_paths.len(), 1);
        let _ = std::fs::remove_file(kept);
    }
    // One EDL for each track, baked: the clip's sound in a file of its own.
    v.modal_act("kind:0");
    v.modal_act("bake:");
    let out = dir.0.join("edl");
    std::fs::create_dir_all(&out).unwrap();
    v.write_edit_lists(&out);
    work(&mut v);
    let words = v.modal_placed(W, H).unwrap().body.words().join("|");
    assert!(words.contains(".edl"), "{words}");
    assert!(out.join("Episode Media").is_dir());
    // The choices come back the next time.
    v.close_modal();
    v.choose(path, W, H);
    let words = v.modal_placed(W, H).unwrap().body.words().join("|");
    assert!(words.contains("EDL holds one clip"), "{words}");
}

#[test]
fn a_project_file_opens_and_a_broken_one_says_why() {
    let dir = Folder::new("rpp");
    tone(&dir.0.join("Host.wav"), 2);
    let text = r#"<REAPER_PROJECT 0.1 "7.0" 1
  SAMPLERATE 48000 1 0
  <TRACK {A}
    NAME Host
    <ITEM
      POSITION 1.5
      LENGTH 1
      NAME Hello
      <SOURCE WAVE
        FILE "Host.wav"
      >
    >
  >
>
"#;
    let p = dir.0.join("Show.rpp");
    std::fs::write(&p, text).unwrap();
    let (s, said) = import(&p).unwrap();
    assert_eq!(said, "Imported 1 track and 1 clip.");
    assert_eq!(s.tracks[0].clips[0].start, 72_000);
    for ext in ["sesx", "ses", "aup3", "otio", "dawproject", "aaf"] {
        let p = dir.0.join(format!("Bad.{ext}"));
        std::fs::write(&p, b"nothing like it").unwrap();
        assert!(!import(&p).unwrap_err().is_empty(), "{ext}");
    }
    assert!(!is_project(Path::new("a.wav")) && !is_project(Path::new("a.altaudio")));
}

#[test]
fn a_file_that_moved_is_listed_and_linked() {
    let dir = Folder::new("link");
    let file = dir.0.join("Host.wav");
    tone(&file, 3);
    let mut v = view(&dir.0, &file);
    let i = v.files.len() - 1;
    // It is gone from where it was.
    let now = dir.0.join("Moved.wav");
    std::fs::rename(&file, &now).unwrap();
    v.files.clear();
    v.list_unread(&file, None, true);
    assert_eq!(v.files.len(), 1);
    let _ = i;
    let why = v.files[0].error.clone().unwrap();
    assert!(why.contains("Link Media"), "{why}");
    if let Ok(to) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, &v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(Path::new(&to).join("unread.png"), png).unwrap();
    }
    // It opens nothing and lands on no track.
    let was = v.scene;
    v.open_file(0);
    assert_eq!(v.scene, was);
    v.pick_files(&[0]);
    v.context_act("insert:here", W, H);
    assert_eq!(v.tracks[0].clips.len(), 1);
    v.context_act("file:link", W, H);
    assert_eq!(v.want_link.take(), Some(0));

    let (wave, pcm) = read(&now);
    v.link_file(&file, &now, wave, Some(pcm.into()));
    assert!(v.files[0].error.is_none());
    assert_eq!(v.files[0].name, "Moved.wav");
    let paths = |v: &View| {
        let s = v.session_now().unwrap();
        s.media.iter().map(|m| m.path.clone()).collect::<Vec<_>>()
    };
    assert!(
        paths(&v).contains(&now) && !paths(&v).contains(&file),
        "{:?} {:?}",
        paths(&v),
        v.chosen
    );
    let label = v.history.snapshot().undo_label;
    assert_eq!(label.as_deref(), Some("Link Media"));
    let clip = &v.tracks[0].clips[0];
    assert!(v.media[clip.media.unwrap()].is_some());
    v.undo();
    assert!(paths(&v).contains(&file));
    // Letting errors go leaves the rest alone.
    v.list_unread(Path::new("/nowhere/gone.wav"), None, false);
    assert_eq!(v.files.len(), 2);
    v.context_act("file:dismiss", W, H);
    assert_eq!(v.files.len(), 1);
}

#[test]
fn imported_files_join_the_session_and_undo_takes_them_out() {
    let dir = Folder::new("import");
    let (a, b, c) = (
        dir.0.join("a.wav"),
        dir.0.join("b.wav"),
        dir.0.join("c.wav"),
    );
    for f in [&a, &b, &c] {
        tone(f, 1);
    }
    let mut v = view(&dir.0, &a);
    let steps = v.history.snapshot().entries.len();
    let names = |v: &View| v.files.iter().map(|f| f.name.clone()).collect::<Vec<_>>();
    for f in [&b, &c] {
        let (wave, pcm) = read(f);
        v.list_read(Some(f), wave, Some(pcm.into()), 48_000);
    }
    v.join_imported();
    // What was open stays open, and it is one step.
    assert_eq!(v.scene, Scene::Multitrack);
    assert_eq!(v.history.snapshot().entries.len(), steps + 1);
    assert_eq!(
        v.history.snapshot().undo_label.as_deref(),
        Some("Import 2 Files")
    );
    assert_eq!(names(&v), ["a.wav", "b.wav", "c.wav"]);
    let saved = |v: &View| {
        let s = v.session_on_disk(48_000).unwrap();
        s.media
            .iter()
            .filter(|m| m.path == b || m.path == c)
            .count()
    };
    assert_eq!(saved(&v), 2, "they are saved with the session");
    v.undo();
    assert_eq!(names(&v), ["a.wav"]);
    assert_eq!(saved(&v), 0);
    v.redo();
    assert_eq!(names(&v).len(), 3);
    // One of them on a track plays the same file, and is not there twice.
    let i = v.files.iter().position(|f| f.name == "b.wav").unwrap();
    v.playhead = 5.0;
    v.pick_files(&[i]);
    v.context_act("insert:here", W, H);
    assert_eq!(v.tracks[0].clips.len(), 2, "{:?}", v.chosen);
    assert_eq!(saved(&v), 2);
    // The History panel's rows do the same as Undo.
    v.jump_to(0);
    assert!(!names(&v).contains(&"c.wav".to_string()), "{:?}", names(&v));
}

/// A `.ptx` session opens like any other: its tracks, clips and buses, and what was left out.
#[test]
fn a_ptx_session_comes_across() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../src-tauri/vendor/ptx-format/fixtures/CR_max3.ptx");
    assert!(aae_native_ui::open_others::is_project(&file));
    let (s, said) = aae_native_ui::open_others::import(&file).unwrap();
    assert_eq!(s.buses.len(), 3);
    assert!(s.tracks.iter().any(|t| t.name == "Au_Gtr_St L"));
    assert!(said.starts_with("Imported 8 tracks and "), "{said}");
    assert!(said.contains("MIDI and instrument tracks"), "{said}");
}

#[test]
fn a_video_editors_aaf_opens() {
    let real = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../src-tauri/tests/fixtures/premiere-external-audio.aaf");
    assert!(is_project(&real));
    let (s, said) = import(&real).unwrap();
    assert_eq!(s.tracks.len(), 3);
    assert!(said.starts_with("Imported 3 tracks and 3 clips"), "{said}");
}

/// A session from before AAC files were read from where their sound begins: it opens sounding the
/// same, asks once, and moves the clip as one undo step.
#[test]
fn late_clips_of_an_older_session_are_offered_a_move() {
    let dir = Folder::new("late");
    let clicks =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../src-tauri/tests/fixtures/clicks-48k.m4a");
    let file = dir.0.join("Host.m4a");
    std::fs::copy(clicks, &file).unwrap();
    let wav = dir.0.join("Host.wav");
    tone(&wav, 3);
    let mut s = view(&dir.0, &wav).session_now().unwrap();
    s.media[0].path = file;
    let c = &mut s.tracks[0].clips[0];
    (c.start, c.source_in, c.source_out) = (48_000, 0, 48_000);
    s.media[0].length = 49_024;
    s.sound_starts = None;
    let path = dir.0.join("Old.altaudio");
    aae_native_ui::session::file::save(&s, &path, &[]).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("sound_starts"));

    let open = || {
        let mut v = View::demo(Scene::Multitrack);
        v.clear_session();
        let l = aae_native_ui::model::load(&path).unwrap();
        (v.tracks, v.master) = (l.tracks, l.master);
        v.session_source = Some((path.clone(), text.clone()));
        v
    };
    let at = |v: &View| {
        let c = &v.tracks[0].clips[0];
        ((c.start * 48_000.0).round(), (c.offset * 48_000.0).round())
    };
    let mut v = open();
    // The click is at the moment it was.
    assert_eq!(at(&v), (49_024.0, 0.0));
    v.ask_late_clips();
    assert!(v.modal.is_some());
    v.modal_act("move");
    assert!(v.modal.is_none());
    assert_eq!(at(&v), (48_000.0, 0.0));
    v.ask_late_clips();
    assert!(v.modal.is_none(), "asked again");
    let saved = serde_json::to_string(&v.session_now().unwrap()).unwrap();
    assert!(saved.contains("\"sound_starts\":{}"), "{saved}");
    v.undo();
    assert_eq!(at(&v), (49_024.0, 0.0));

    // Another dialog in the way: it is asked after that one.
    let mut v = open();
    v.choose("Help > About Altered Audio Editor", W, H);
    assert!(v.modal.is_some());
    v.ask_late_clips();
    v.modal_act("close");
    assert!(v.modal.is_none());
    v.late_tick();
    assert!(v.modal.is_some(), "never asked");
    v.modal_act("leave");
    assert_eq!(at(&v), (49_024.0, 0.0));
    v.ask_late_clips();
    assert!(v.modal.is_none());
}
