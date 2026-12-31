// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! New Session, New Audio File, Save as Session Template and Recording Options.
#![cfg(feature = "media")]

use aae_native_ui::shell::{Scene, View};

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// A folder of this test's own, emptied first.
fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("aae-start-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn view(dir: &std::path::Path) -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.settings_dir = Some(dir.to_path_buf());
    v
}

#[test]
fn a_new_session_has_six_tracks_on_disk_and_is_loaded_by_the_window() {
    let dir = folder("new");
    let mut v = view(&dir);
    v.choose("File > New Session...", W, H);
    v.new_session_folder(&dir);
    v.modal_act("apply");
    let (path, temporary) = v.want_session.take().expect("asked to load it");
    assert!(!temporary && path.starts_with(&dir));
    let loaded = aae_native_ui::model::load(&path).unwrap();
    assert_eq!(loaded.tracks.len(), 6);
}

#[test]
fn a_session_saved_as_a_template_is_offered_to_new_sessions() {
    let dir = folder("template");
    let mut v = view(&dir);
    v.choose("File > New Session...", W, H);
    v.new_session_folder(&dir);
    v.modal_act("apply");
    v.tracks.truncate(2);
    v.name = "My Show".into();
    v.master.base = None;
    v.session_source = None;
    v.media.clear();
    for t in &mut v.tracks {
        t.clips.clear();
    }
    v.choose("File > Save as Session Template...", W, H);
    v.modal_act("apply");
    let said = v.chosen.clone().unwrap_or_default();
    assert!(said.starts_with("Saved the template \"My Show\""), "{said}");
    let list = aae_native_ui::session_start::list_in(&dir.join("templates"));
    assert!(list.iter().any(|t| t.name == "My Show" && t.tracks == 2));
    // Delete asks for a second press, and takes the template's file away.
    let at = list.iter().position(|t| t.name == "My Show").unwrap();
    v.choose("File > New Session...", W, H);
    v.modal_act(&format!("template:{at}"));
    v.modal_act("untemplate");
    assert!(list[at].path.is_file(), "the first press only asks");
    v.modal_act("untemplate");
    assert!(!list[at].path.exists());
    v.modal_act("close");
}

#[test]
fn recording_options_are_kept() {
    let dir = folder("record");
    let mut v = view(&dir);
    assert!(v.record_options().punch);
    v.choose(
        "Multitrack > Playback and Recording > Recording Options...",
        W,
        H,
    );
    v.modal_act("punch");
    v.modal_act("apply");
    assert!(!v.record_options().punch);
}

/// An input that has kept four seconds for the track that asked.
struct Keeping(std::rc::Rc<std::cell::RefCell<Vec<aae_native_ui::sound::TakeAsk>>>);

impl aae_native_ui::sound::Recorder for Keeping {
    fn start(
        &mut self,
        asks: Vec<aae_native_ui::sound::TakeAsk>,
        _dir: Option<&std::path::Path>,
    ) -> Result<(), String> {
        *self.0.borrow_mut() = asks;
        Ok(())
    }
    fn stop(&mut self) {}
    fn finished(&mut self) -> Option<Result<Vec<aae_native_ui::sound::TakeDone>, String>> {
        None
    }
    fn now(&mut self) -> aae_native_ui::sound::TakesNow {
        let kept = |a: &aae_native_ui::sound::TakeAsk| (a.key.clone(), a.keep.min(4.0));
        aae_native_ui::sound::TakesNow {
            kept: self.0.borrow().iter().map(kept).collect(),
            ..Default::default()
        }
    }
}

fn shot(v: &View, name: &str) {
    if let Ok(to) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(2 * W as usize, 2 * H as usize, 2.0, v);
        let png = aae_native_ui::encode_png(2 * W as u32, 2 * H as u32, &c.to_rgba());
        std::fs::write(std::path::Path::new(&to).join(name), png).unwrap();
    }
}

#[test]
fn time_from_before_record_is_asked_for_shown_and_can_be_any_number_of_seconds() {
    use aae_native_ui::dialogs::{dialog_for, Op};
    let dir = folder("before");
    let mut v = view(&dir);
    let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    v.recorder = Some(Box::new(Keeping(asked.clone())));
    v.load_settings();
    v.tracks[0].armed = true;
    v.sync_meters();
    assert_eq!(asked.borrow()[0].keep, 0.0, "off until it is set");
    // Set on the Settings page, where any number can be typed.
    let page = "Edit > Settings > Playback and Recording";
    for (typed, want) in [
        ("10", 10.0),
        ("7", 7.0),
        ("99", 30.0),
        ("0", 0.0),
        ("10", 10.0),
    ] {
        v.choose(page, W, H);
        let d = dialog_for(Scene::Multitrack, page).unwrap();
        let label = |o: &Op| matches!(o, Op::Text { text, .. } if text == "Keep the last");
        let at = d.ops.iter().position(label).expect("the page has it");
        let field = |o: &Op| matches!(o, Op::Text { input: true, .. });
        let at = at + d.ops[at..].iter().position(field).unwrap();
        v.dialog_texts.insert(at, typed.into());
        v.dialog_scroll = (page.into(), 9999.0);
        shot(&v, "before-settings.png");
        let (d, _) = v.dialog_shown(W, H).unwrap();
        let ok = d.ops.iter().find_map(|o| match o {
            Op::Button {
                x, y, w, h, label, ..
            } if label == "OK" => Some(egui::pos2(x + w / 2.0, y + h / 2.0)),
            _ => None,
        });
        v.click(W, H, ok.expect("OK"));
        assert_eq!(v.record_options().keep_sec, want, "{typed}");
        v.sync_meters();
        assert_eq!(asked.borrow()[0].keep as f64, want);
    }
    // The other box shows the same, and keeps it.
    v.choose(
        "Multitrack > Playback and Recording > Recording Options...",
        W,
        H,
    );
    shot(&v, "before-options.png");
    v.modal_act("apply");
    assert_eq!(v.record_options().keep_sec, 10.0);
    // Four of ten seconds: said when the pointer rests on R, and drawn under it.
    let _ = v.takes_done();
    assert_eq!(v.board.kept.get(&0), Some(&0.4));
    let editor = aae_native_ui::shell::layout(W, H).editor;
    let at = egui::pos2(editor.min.x + 131.0, editor.min.y + 106.0);
    let said = v.hint_at(W, H, at).unwrap();
    assert!(
        said.starts_with("Armed. The last 4 s are in memory."),
        "{said}"
    );
    shot(&v, "before-mark.png");
    // A track opened only for its meter keeps nothing.
    v.choose(
        "Multitrack > Playback and Recording > Meter Input Signal",
        W,
        H,
    );
    v.sync_meters();
    assert!(asked.borrow()[1..].iter().all(|a| a.keep == 0.0));
}

#[test]
fn a_new_audio_file_is_empty_and_still_draws_and_edits() {
    let dir = folder("audio");
    let mut v = view(&dir);
    v.choose("File > New Audio File...", W, H);
    v.modal_act("channels:1");
    v.modal_act("apply");
    assert_eq!(v.scene, Scene::Waveform);
    assert_eq!(v.wave.length, 0);
    let _ = aae_native_ui::render_view(1600, 900, 1.6, &v);
    v.choose("Edit > Select > Select All", W, H);
    v.choose("Edit > Delete", W, H);
    v.double_click(W, H, egui::pos2(700.0, 400.0));
    let _ = aae_native_ui::render_view(1600, 900, 1.6, &v);
}
