// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! MIDI tracks: added with Music Mode on, notes drawn on the piano roll, clips moved between
//! tracks, and the notes out to a MIDI file and back.
#![cfg(feature = "media")]

use aae_native_ui::keys::Press;
use aae_native_ui::midi_edit::{Clip, Note};
use aae_native_ui::shell::{Scene, View};
use egui::{pos2, Pos2};

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn clips(v: &View, i: usize) -> Vec<Clip> {
    v.tracks[i].midi.as_ref().unwrap().clips.clone()
}

fn drag(v: &mut View, from: Pos2, to: Pos2) {
    v.click(W, H, from);
    v.pointer_dragged(W, H, to);
    v.released();
}

fn key(v: &mut View, ctrl: bool, name: &str) {
    v.roll_key(&Press {
        ctrl,
        alt: false,
        shift: false,
        key: name.into(),
    });
}

fn shot(v: &View, name: &str) {
    if let Ok(dir) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(format!("{dir}/{name}.png"), png).unwrap();
    }
}

#[test]
fn midi_tracks_from_the_first_note_to_a_file() {
    let dir = std::env::temp_dir().join(format!("aae-native-midi-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.clear_session();
    v.scene = Scene::Multitrack;
    v.settings_dir = Some(dir.clone());
    let before = v.tracks.len();
    // Music Mode is off: nothing is added, and it says why.
    v.choose("Multitrack > Tracks > Add Track > MIDI Track", W, H);
    assert_eq!(v.tracks.len(), before);
    assert!(v.chosen.as_ref().unwrap().contains("Music Mode"));
    v.choose("View > Music Mode", W, H);
    for _ in 0..2 {
        v.choose("Multitrack > Tracks > Add Track > MIDI Track", W, H);
    }
    assert_eq!(v.tracks.len(), before + 2);
    let (one, two) = (before, before + 1);
    // Where the lanes are.
    let l = aae_native_ui::shell::layout(W, H);
    let lane_x = l.editor.min.x + 214.0;
    let tl = v.timeline();
    let mut y = l.editor.min.y + 96.0;
    for t in &v.tracks[..one] {
        y += t.row.height;
    }
    let (y1, y2) = (y + 60.0, y + v.tracks[one].row.height + 60.0);
    // At 120 beats a minute a beat is half a second.
    let x = |beat: f32| tl.x(lane_x, beat / 2.0);
    // A double press makes a clip of one bar, and another opens its notes.
    v.double_click(W, H, pos2(x(5.0), y1));
    assert_eq!(clips(&v, one).len(), 1, "{:?}", v.chosen);
    let c = &clips(&v, one)[0];
    assert_eq!((c.start, c.length), (4.0, 4.0));
    v.double_click(W, H, pos2(x(5.0), y1));
    assert!(v.roll_open());
    // Notes: one drawn an eighth long, one a beat later, then the first one up two keys.
    let p = v.modal_placed(W, H).unwrap().inside;
    let beat = (p.width() - 46.0 - 16.0) / 4.0;
    let at = |b: f32, dy: f32| pos2(p.min.x + 46.0 + b * beat, p.center().y + dy);
    drag(&mut v, at(0.05, 0.0), at(0.5, 0.0));
    drag(&mut v, at(1.05, 28.0), at(1.5, 28.0));
    drag(&mut v, at(0.25, 0.0), at(0.25, -28.0));
    shot(&v, "roll");
    v.modal_act("done");
    assert!(!v.roll_open());
    let notes = clips(&v, one)[0].notes.clone();
    assert_eq!(notes.len(), 2);
    let starts: Vec<f64> = notes.iter().map(|n| n.start).collect();
    assert_eq!(starts, [0.0, 1.0]);
    assert_eq!((notes[0].length, notes[1].length), (0.75, 1.25));
    assert_eq!(notes[0].pitch - notes[1].pitch, 4.0);
    // Copied and pasted at the last spot pressed, in the same roll.
    v.double_click(W, H, pos2(x(5.0), y1));
    key(&mut v, true, "A");
    key(&mut v, true, "C");
    drag(&mut v, at(3.05, 60.0), at(3.05, 60.0));
    key(&mut v, false, "Delete");
    key(&mut v, true, "V");
    v.modal_act("done");
    let c = clips(&v, one)[0].clone();
    assert_eq!(c.notes.len(), 4);
    // The second one goes past the bar, so the clip is two bars long now.
    assert_eq!((c.notes[3].start, c.length), (4.0, 8.0));
    v.choose("Edit > Undo", W, H);
    assert_eq!(clips(&v, one)[0].notes.len(), 2);
    // Dragged two beats later, then onto the other track.
    drag(&mut v, pos2(x(5.0), y1), pos2(x(7.0), y1));
    assert_eq!(clips(&v, one)[0].start, 6.0);
    drag(&mut v, pos2(x(7.0), y1), pos2(x(5.0), y2));
    assert!(clips(&v, one).is_empty());
    assert_eq!(clips(&v, two)[0].start, 4.0);
    // Its end makes it longer; with Alt the notes stretch with it.
    drag(&mut v, pos2(x(8.0) - 2.0, y2), pos2(x(10.0) - 2.0, y2));
    assert_eq!(clips(&v, two)[0].length, 6.0);
    v.alt = true;
    drag(&mut v, pos2(x(10.0) - 2.0, y2), pos2(x(16.0) - 2.0, y2));
    v.alt = false;
    let c = clips(&v, two)[0].clone();
    assert!((c.length - 12.0).abs() < 0.05, "{}", c.length);
    assert!((c.notes[1].start - 2.0).abs() < 0.05);
    shot(&v, "lanes");
    // Out to a file and back: one more track, with the same notes.
    let file = dir.join("song.mid");
    v.export_midi(&file);
    assert!(
        v.chosen.as_ref().unwrap().contains("1 track"),
        "{:?}",
        v.chosen
    );
    v.import_midi(&file);
    assert_eq!(v.tracks.len(), before + 3);
    let back = clips(&v, before + 2)[0].notes.clone();
    let near = |a: &Note, b: &Note| (a.start - b.start - 4.0).abs() < 0.01 && a.pitch == b.pitch;
    assert!(
        back.iter().zip(&c.notes).all(|(a, b)| near(a, b)),
        "{back:?}"
    );
    // What is saved holds it all, and Delete takes a chosen clip out.
    let s = v.session_now().unwrap();
    assert_eq!(s.tracks[two].midi_clips[0].notes.len(), 2);
    v.click(W, H, pos2(x(6.0), y2));
    v.released();
    v.delete_selected();
    assert!(clips(&v, two).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

/// What the recorder was told of armed MIDI tracks: their places, the tempo, the bound notes.
type Told = Vec<(Vec<usize>, serde_json::Value)>;

/// A keyboard on which one key was held for a second, from half a second in.
struct FakeKeys(std::rc::Rc<std::cell::RefCell<Told>>, bool);

impl aae_native_ui::sound::Recorder for FakeKeys {
    fn start(
        &mut self,
        _: Vec<aae_native_ui::sound::TakeAsk>,
        dir: Option<&std::path::Path>,
    ) -> Result<(), String> {
        assert!(dir.is_none(), "there is no input to record");
        Ok(())
    }
    fn stop(&mut self) {}
    fn finished(&mut self) -> Option<Result<Vec<aae_native_ui::sound::TakeDone>, String>> {
        None
    }
    fn keys(
        &mut self,
        tracks: Vec<(usize, serde_json::Value)>,
        tempo: serde_json::Value,
        _: Vec<(u8, u8)>,
    ) {
        let places = tracks.iter().map(|t| t.0).collect();
        self.0.borrow_mut().push((places, tempo));
    }
    fn keys_begin(&mut self) {
        self.1 = true;
    }
    fn keys_took(&mut self) -> Vec<(usize, Vec<aae_native_ui::midi_take::Played>)> {
        assert!(std::mem::take(&mut self.1));
        let last = self.0.borrow().last().unwrap().0[0];
        let n = aae_native_ui::midi_take::Played {
            pitch: 64,
            velocity: 80,
            from: 2.5,
            to: 3.5,
        };
        vec![(last, vec![n])]
    }
}

#[test]
fn a_keyboard_is_recorded_onto_an_armed_midi_track() {
    use aae_native_ui::shell::Transport;
    let dir = std::env::temp_dir().join(format!("aae-native-keys-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.clear_session();
    v.scene = Scene::Multitrack;
    v.settings_dir = Some(dir.clone());
    v.choose("View > Music Mode", W, H);
    v.choose("Multitrack > Tracks > Add Track > MIDI Track", W, H);
    let told = std::rc::Rc::new(std::cell::RefCell::new(Told::new()));
    v.recorder = Some(Box::new(FakeKeys(told.clone(), false)));
    let i = v.tracks.len() - 1;
    // Its R button, where it is drawn.
    let l = aae_native_ui::shell::layout(W, H);
    let mut y = l.editor.min.y + 96.0;
    for t in &v.tracks[..i] {
        y += t.row.height;
    }
    let mut x = l.editor.min.x + 75.0;
    while !v.tracks[i].armed && x < l.editor.min.x + 210.0 {
        v.click(W, H, pos2(x, y + 12.0));
        v.released();
        if v.tracks[i].muted || v.tracks[i].solo {
            v.undo();
        }
        x += 23.0;
    }
    assert!(v.tracks[i].armed, "it can be armed");
    shot(&v, "armed");
    v.playhead = 2.0;
    v.press(Transport::Record);
    assert!(v.recording, "{:?}", v.chosen);
    {
        let told = told.borrow();
        let (places, tempo) = told.last().unwrap();
        assert_eq!(places, &[i]);
        assert_eq!(tempo["bpm"], 120.0);
    }
    v.press(Transport::Record);
    assert!(v.taking.is_none() && !v.playing);
    let c = clips(&v, i);
    // At 120 a bar is two seconds: the note is in the second one.
    assert_eq!((c.len(), c[0].start, c[0].length), (1, 4.0, 4.0));
    let n = &c[0].notes[0];
    assert_eq!((n.start, n.length, n.pitch), (1.0, 2.0, 64.0));
    v.undo();
    assert!(clips(&v, i).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}
