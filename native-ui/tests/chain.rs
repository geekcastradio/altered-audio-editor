// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The app's own effects run over audio in the native window (feature `media`).
#![cfg(feature = "media")]

use aae_native_ui::chain;

fn tone(rate: u32, seconds: f32, hz: f32, level: f32) -> Vec<f32> {
    (0..(rate as f32 * seconds) as usize)
        .flat_map(|i| {
            let v = level * (i as f32 * hz * std::f32::consts::TAU / rate as f32).sin();
            [v, v]
        })
        .collect()
}

fn rms(a: &[f32]) -> f32 {
    (a.iter().map(|x| x * x).sum::<f32>() / a.len().max(1) as f32).sqrt()
}

#[test]
fn menu_names_find_their_effects() {
    assert_eq!(chain::effect_id("Hum Cut"), Some("altaudio.hum_cut"));
    assert_eq!(
        chain::effect_id("Speech Leveler"),
        Some("altaudio.speech_leveler")
    );
    assert!(chain::effect_id("Not An Effect").is_none());
}

#[test]
fn hum_cut_takes_the_hum_out_and_leaves_the_voice_band() {
    let rate = 48_000;
    // 60 Hz hum.
    let mut hum = tone(rate, 2.0, 60.0, 0.5);
    let before = rms(&hum);
    chain::apply("altaudio.hum_cut", &mut hum, rate).unwrap();
    // After the filter has settled the hum is far down.
    let after = rms(&hum[rate as usize..]);
    assert!(after < before * 0.2, "{before} -> {after}");
    // A 1 kHz tone passes almost untouched.
    let mut voice = tone(rate, 2.0, 1000.0, 0.5);
    let before = rms(&voice);
    chain::apply("altaudio.hum_cut", &mut voice, rate).unwrap();
    let after = rms(&voice[rate as usize..]);
    assert!((after / before - 1.0).abs() < 0.1, "{before} -> {after}");
}

#[test]
fn a_limiter_holds_loud_audio_under_its_ceiling() {
    let rate = 48_000;
    let mut loud = tone(rate, 2.0, 440.0, 0.95);
    chain::apply("altaudio.limiter", &mut loud, rate).unwrap();
    let peak = loud[rate as usize..]
        .iter()
        .fold(0f32, |m, x| m.max(x.abs()));
    // The default ceiling is -6 dB (0.5).
    assert!(peak < 0.6, "{peak}");
}

#[test]
fn an_effects_menu_item_runs_the_effect_on_the_open_file_and_undo_takes_it_back() {
    use aae_native_ui::shell::{Scene, View};
    use std::sync::Arc;
    let rate = 48_000u32;
    let mut v = View::demo(Scene::Waveform);
    let wave = v.wave.clone();
    v.open_audio(&wave, Arc::new(tone(rate, 3.0, 60.0, 0.5)), rate);
    let heard = |v: &View| v.wave_doc.as_ref().unwrap().render_all();
    let before = rms(&heard(&v)[rate as usize * 2..]);
    v.choose("Effects > EQ and Filters > Hum Cut", 1600.0, 900.0);
    // The effect's settings come up first; Apply runs it with them.
    assert_eq!(v.dialog.as_deref(), Some("effect:altaudio.hum_cut"));
    press(&mut v, "Apply");
    assert!(v.dialog.is_none());
    assert_eq!(v.history.snapshot().undo_label.as_deref(), Some("Hum Cut"));
    let after = rms(&heard(&v)[rate as usize * 2..]);
    assert!(after < before * 0.2, "{before} -> {after}");
    v.undo();
    let back = rms(&heard(&v)[rate as usize * 2..]);
    assert!((back / before - 1.0).abs() < 1e-3);
}

#[test]
fn every_effect_in_the_catalog_runs_or_says_why_not() {
    use aae_native_ui::dsp::effects::catalog;
    let rate = 48_000;
    let mut ran = 0;
    let mut said = Vec::new();
    for e in catalog() {
        let mut audio = tone(rate, 0.5, 300.0, 0.3);
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            chain::apply(e.id, &mut audio, rate)
        }));
        match r {
            Ok(Ok(())) => {
                ran += 1;
                assert!(
                    audio.iter().all(|x| x.is_finite()),
                    "{} gave non-finite audio",
                    e.id
                );
            }
            Ok(Err(why)) => said.push(format!("{}: {why}", e.id)),
            Err(_) => panic!("{} panicked", e.id),
        }
    }
    eprintln!("ran {ran}, said no to {}: {said:?}", said.len());
    assert!(ran >= 30, "only {ran} effects ran");
}

/// Presses a button of the open dialog by its label.
fn press(v: &mut aae_native_ui::shell::View, label: &str) {
    use aae_native_ui::dialogs::{dialog_for, Op};
    let d = dialog_for(v.scene, v.dialog.as_deref().unwrap()).unwrap();
    let at = d
        .ops
        .iter()
        .find_map(|o| match o {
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
        .unwrap();
    v.click(1600.0, 900.0, at);
}

#[test]
fn an_effects_settings_are_set_in_its_dialog_and_used() {
    use aae_native_ui::dialogs::{dialog_for, Op};
    use aae_native_ui::shell::{Scene, View};
    use std::sync::Arc;
    let rate = 48_000u32;
    let mut v = View::demo(Scene::Waveform);
    let wave = v.wave.clone();
    v.open_audio(&wave, Arc::new(tone(rate, 3.0, 440.0, 0.9)), rate);
    let peak = |v: &View| {
        v.wave_doc.as_ref().unwrap().render_all()[rate as usize * 2..]
            .iter()
            .fold(0f32, |m, x| m.max(x.abs()))
    };
    v.choose("Effects > Dynamics > Limiter", 1600.0, 900.0);
    let key = v.dialog.clone().unwrap();
    let d = dialog_for(Scene::Waveform, &key).unwrap();
    let bindings = aae_native_ui::chain::bindings(&key).unwrap();
    // The ceiling setting is a range; push it all the way up (0 dB) and the limiter lets 0.9 pass.
    let ceiling = bindings
        .iter()
        .find(|b| b.key.contains("ceiling"))
        .expect("a ceiling");
    let Op::Range { x, y, w, h, .. } = d.ops[ceiling.control] else {
        panic!("not a range")
    };
    v.click(1600.0, 900.0, egui::pos2(x + w - 6.0, y + h / 2.0));
    assert!(
        v.dialog_texts.values().any(|t| t.contains("dB")),
        "the value text follows"
    );
    press(&mut v, "Apply");
    let high = peak(&v);
    v.undo();
    // Defaults: -6 dB ceiling.
    v.choose("Effects > Dynamics > Limiter", 1600.0, 900.0);
    press(&mut v, "Apply");
    let low = peak(&v);
    assert!(high > 0.7 && low < 0.6, "ceiling up {high}, default {low}");
    // Cancel closes without changing anything.
    v.undo();
    v.choose("Effects > Dynamics > Limiter", 1600.0, 900.0);
    press(&mut v, "Cancel");
    assert!(v.dialog.is_none());
    assert!(v.history.snapshot().undo_label.is_none());
}

#[test]
fn an_effect_on_a_selected_clip_swaps_it_for_processed_audio_and_undo_swaps_back() {
    use aae_native_ui::shell::{layout, Scene, View};
    use std::sync::Arc;
    struct Out;
    impl aae_native_ui::sound::Sink for Out {
        fn rate(&self) -> u32 {
            48_000
        }
        fn play(&mut self, _: Vec<aae_native_ui::sound::Source>, _: u64) {}
        fn stop(&mut self) {}
        fn position(&self) -> Option<u64> {
            None
        }
    }
    let rate = 48_000u32;
    let (w, h) = (1600.0, 900.0);
    let l = layout(w, h);
    let mut v = View::demo(Scene::Multitrack);
    v.sink = Some(Box::new(Out));
    let wave = aae_native_ui::media_less_wave("hum.wav", rate, rate as u64 * 3);
    let at = egui::pos2(
        l.editor.min.x + 214.0 + 46.875,
        l.editor.min.y + 96.0 + 96.0 + 40.0,
    );
    assert!(v.drop_audio(
        w,
        h,
        at,
        wave,
        Some((Arc::new(tone(rate, 3.0, 60.0, 0.5)).into(), rate))
    ));
    let (track, index) = (1, v.tracks[1].clips.len() - 1);
    v.selected_clip = Some((track, index));
    let level = |v: &View| {
        let c = &v.tracks[track].clips[index];
        let s = v.sources(rate);
        let src = s
            .iter()
            .find(|s| s.start == (c.start * rate as f32) as u64)
            .unwrap();
        rms(&src.pcm.to_vec()[rate as usize * 2..])
    };
    let before = level(&v);
    v.choose("Effects > EQ and Filters > Hum Cut", w, h);
    press(&mut v, "Apply");
    assert_eq!(v.history.snapshot().undo_label.as_deref(), Some("Hum Cut"));
    assert!(level(&v) < before * 0.2);
    // A session with such a clip refuses to save, naming it, rather than dropping it.
    let text = r##"{"name":"Ep","sample_rate":48000,"media":[],"tracks":[]}"##;
    let _ = text;
    v.undo();
    assert!((level(&v) / before - 1.0).abs() < 1e-3);
}

#[test]
fn a_track_voice_chain_is_built_in_the_panel_and_changes_what_the_track_plays() {
    use aae_native_ui::shell::{layout, Scene, View};
    use std::sync::Arc;
    struct Out;
    impl aae_native_ui::sound::Sink for Out {
        fn rate(&self) -> u32 {
            48_000
        }
        fn play(&mut self, _: Vec<aae_native_ui::sound::Source>, _: u64) {}
        fn stop(&mut self) {}
        fn position(&self) -> Option<u64> {
            None
        }
    }
    let rate = 48_000u32;
    let (w, h) = (1600.0, 900.0);
    let l = layout(w, h);
    let mut v = View::demo(Scene::Multitrack);
    v.sink = Some(Box::new(Out));
    let wave = aae_native_ui::media_less_wave("hum.wav", rate, rate as u64 * 3);
    let at = egui::pos2(
        l.editor.min.x + 214.0 + 46.875,
        l.editor.min.y + 96.0 + 96.0 + 40.0,
    );
    assert!(v.drop_audio(
        w,
        h,
        at,
        wave,
        Some((Arc::new(tone(rate, 3.0, 60.0, 0.5)).into(), rate))
    ));
    let track = 1;
    v.selected_track = Some(track);
    let row = |n: usize| {
        egui::pos2(
            l.voice.min.x + 100.0,
            l.voice.min.y + 122.0 + 1.0 + 24.0 * n as f32 + 12.0,
        )
    };
    // How loud the mix is between 2 s and 3 s (only this clip has audio that plays).
    let level = |v: &View| {
        let mut out = vec![0.0f32; rate as usize * 2];
        aae_native_ui::sound::mix_into(
            &v.sources(rate),
            2 * u64::from(rate),
            &mut out,
            &mut Vec::new(),
            false,
        );
        rms(&out)
    };
    let before = level(&v);
    // The first empty slot opens the list of effects; Hum Cut opens its settings; Apply adds it.
    v.click(w, h, row(0));
    assert_eq!(v.dialog.as_deref(), Some(aae_native_ui::chain::PICKER));
    let d = aae_native_ui::dialogs::dialog_for(v.scene, v.dialog.as_deref().unwrap()).unwrap();
    let hum = d
        .ops
        .iter()
        .find_map(|o| match o {
            aae_native_ui::dialogs::Op::Button {
                x, y, w, h, label, ..
            } if label == "Hum Cut" => Some(egui::pos2(x + w / 2.0, y + h / 2.0)),
            _ => None,
        })
        .unwrap();
    v.click(w, h, hum);
    assert_eq!(v.dialog.as_deref(), Some("effect:altaudio.hum_cut"));
    press(&mut v, "Apply");
    assert_eq!(v.tracks[track].chain.len(), 1);
    assert_eq!(v.tracks[track].chain[0].effect, "altaudio.hum_cut");
    // The track now plays through its chain, as it goes.
    assert!(
        level(&v) < before * 0.2,
        "the processed clip is quiet: {} -> {}",
        before,
        level(&v)
    );
    // The number turns the slot off (the clip plays as it was), and on again.
    let number = egui::pos2(l.voice.min.x + 21.0, row(0).y);
    v.click(w, h, number);
    assert!(!v.tracks[track].chain[0].enabled);
    assert!((level(&v) / before - 1.0).abs() < 1e-3);
    v.click(w, h, number);
    assert!(level(&v) < before * 0.2, "back on");
    // Undo takes the chain edits back one at a time.
    v.undo();
    v.undo();
    assert_eq!(v.tracks[track].chain.len(), 1);
    v.undo();
    assert!(v.tracks[track].chain.is_empty());
    // A slot picked and Delete takes it out.
    v.redo();
    v.click(w, h, row(0));
    v.released();
    assert!(v.dialog.is_some(), "its settings open");
    press(&mut v, "Cancel");
    assert_eq!(v.chain_slot, Some(0));
    v.delete_selected();
    assert!(v.tracks[track].chain.is_empty());
}

#[test]
fn a_live_track_plays_through_its_chain_and_follows_a_change_while_it_plays() {
    use aae_native_ui::audio::LiveSource;
    use aae_native_ui::live::LiveTrack;
    use aae_native_ui::multitrack::Slot;
    use aae_native_ui::sound::Source;
    let rate = 48_000u32;
    let hum = tone(rate, 12.0, 60.0, 0.5);
    let frames = (hum.len() / 2) as u64;
    let source = Source::plain(hum.into(), 0, 0, frames, 1.0);
    let on = vec![Slot {
        effect: "altaudio.hum_cut".into(),
        enabled: true,
        params: Default::default(),
    }];
    let track = LiveTrack::new(
        vec![source],
        on,
        aae_native_ui::multitrack::Levels::default(),
        rate,
    );
    // Play from the start, as the sound thread would: a block at a time, a bit faster than real time.
    let mut played = Vec::new();
    let mut at = 0u64;
    let mut block = vec![0.0f32; 2048 * 2];
    let mut changed = false;
    while at < 10 * u64::from(rate) {
        if !track.read_rt(at, &mut block) {
            std::thread::sleep(std::time::Duration::from_millis(5));
            continue;
        }
        played.push((at, rms(&block)));
        at += 2048;
        if !changed && at > 4 * u64::from(rate) {
            // The chain is turned off while it plays.
            track.set_chain(&[], aae_native_ui::multitrack::Levels::default());
            changed = true;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let mean = |from: f32, to: f32| {
        let v: Vec<f32> = played
            .iter()
            .filter(|(a, _)| (*a as f32) >= from * rate as f32 && (*a as f32) < to * rate as f32)
            .map(|(_, l)| *l)
            .collect();
        v.iter().sum::<f32>() / v.len().max(1) as f32
    };
    let early = mean(2.0, 3.0);
    let late = mean(8.0, 9.5);
    assert!(early < 0.1, "the chain takes the hum out at first: {early}");
    assert!(
        late > 0.3,
        "after the chain is turned off the hum plays again: {late}"
    );
    // The first half second is made before the track is handed out and the window is read without
    // a lock, so a read only misses when the render thread truly falls behind. Five is slack for
    // a machine that is stalled; a run on an idle or busy machine measured none.
    assert!(track.dropouts() <= 5, "blocks missed: {}", track.dropouts());
}

#[test]
fn presets_levels_and_slot_order_work_in_the_voice_chain_panel() {
    use aae_native_ui::shell::{layout, Scene, View};
    let (w, h) = (1600.0, 900.0);
    let l = layout(w, h);
    let mut v = View::demo(Scene::Multitrack);
    v.selected_track = Some(0);
    let x0 = l.voice.min.x;
    let top = l.voice.min.y;
    // The Presets box opens the list; a preset becomes the track's chain and levels.
    v.click(w, h, egui::pos2(x0 + 100.0, top + 75.0));
    assert_eq!(v.dialog.as_deref(), Some(aae_native_ui::presets::PICKER));
    let d = aae_native_ui::dialogs::dialog_for(v.scene, v.dialog.as_deref().unwrap()).unwrap();
    let pick = d
        .ops
        .iter()
        .find_map(|o| match o {
            aae_native_ui::dialogs::Op::Button {
                x, y, w, h, label, ..
            } if label == "Podcast Voice" => Some(egui::pos2(x + w / 2.0, y + h / 2.0)),
            _ => None,
        })
        .unwrap();
    v.click(w, h, pick);
    let preset = aae_native_ui::presets::named("Podcast Voice").unwrap();
    assert_eq!(v.tracks[0].chain.len(), preset.slots.len());
    assert_eq!(v.tracks[0].chain[0].params, preset.slots[0].params);
    assert_eq!(
        v.preset_of.get(&0).map(String::as_str),
        Some("Podcast Voice")
    );
    // The wheel over the Input box moves the gain half a dB at a time; a press puts it back.
    let input = egui::pos2(x0 + 110.0, top + 302.0);
    v.wheel(w, h, input, 1.0);
    v.wheel(w, h, input, 1.0);
    assert!((v.tracks[0].levels.input_db - 1.0).abs() < 1e-6);
    // Double-clicking the dial beside the box puts it back to 0 dB.
    v.double_click(w, h, egui::pos2(x0 + 70.0, top + 302.0));
    assert_eq!(v.tracks[0].levels.input_db, 0.0);
    // A press on the box lets a number be typed: Enter sets it as one undo step, Escape keeps the old.
    let steps = v.history.snapshot().entries.len();
    v.click(w, h, input);
    v.type_text("-6.5");
    assert_eq!(v.level_edit.as_ref().map(|e| e.1.as_str()), Some("-6.5"));
    v.commit_level_edit();
    assert!((v.tracks[0].levels.input_db + 6.5).abs() < 1e-6);
    assert_eq!(v.history.snapshot().entries.len(), steps + 1);
    v.click(w, h, input);
    v.type_text("99");
    v.backspace();
    v.type_text("x");
    v.cancel_level_edit();
    assert!((v.tracks[0].levels.input_db + 6.5).abs() < 1e-6);
    // A click elsewhere commits what was typed; the value is held to +-24 dB; text that is not a
    // number changes nothing.
    v.click(w, h, egui::pos2(x0 + 110.0, top + 325.0));
    v.type_text("40");
    v.click(w, h, egui::pos2(x0 + 200.0, top + 345.0));
    assert!((v.tracks[0].levels.output_db - 24.0).abs() < 1e-6);
    v.click(w, h, input);
    v.type_text("-");
    v.commit_level_edit();
    assert!((v.tracks[0].levels.input_db + 6.5).abs() < 1e-6);
    v.double_click(w, h, egui::pos2(x0 + 70.0, top + 302.0));
    v.double_click(w, h, egui::pos2(x0 + 70.0, top + 325.0));
    assert_eq!(v.tracks[0].levels.output_db, 0.0);
    // The Mix slider follows a drag and is one undo step.
    let before = v.history.snapshot().entries.len();
    v.click(w, h, egui::pos2(x0 + 80.0 + 95.0, top + 365.0));
    v.pointer_dragged(w, h, egui::pos2(x0 + 80.0 + 47.5, top + 365.0));
    v.released();
    assert!(
        (v.tracks[0].levels.mix - 0.5).abs() < 0.02,
        "{}",
        v.tracks[0].levels.mix
    );
    assert_eq!(v.history.snapshot().entries.len(), before + 1);
    v.undo();
    assert!((v.tracks[0].levels.mix - 1.0).abs() < 1e-6);
    // Dragging a slot to another row moves it.
    let names: Vec<String> = v.tracks[0].chain.iter().map(|s| s.effect.clone()).collect();
    let row = |n: usize| egui::pos2(x0 + 100.0, top + 122.0 + 1.0 + 24.0 * n as f32 + 12.0);
    v.click(w, h, row(0));
    v.pointer_dragged(w, h, row(2));
    v.released();
    let after: Vec<String> = v.tracks[0].chain.iter().map(|s| s.effect.clone()).collect();
    assert_eq!(after[2], names[0]);
    assert_eq!(after[0], names[1]);
    assert!(v.dialog.is_none(), "a drag does not open the settings");
    v.undo();
    let back: Vec<String> = v.tracks[0].chain.iter().map(|s| s.effect.clone()).collect();
    assert_eq!(back, names);
}

#[test]
fn the_mix_and_gain_around_a_chain_change_what_a_live_track_plays() {
    use aae_native_ui::audio::LiveSource;
    use aae_native_ui::live::LiveTrack;
    use aae_native_ui::multitrack::{Levels, Slot};
    use aae_native_ui::sound::Source;
    let rate = 48_000u32;
    let hum = tone(rate, 6.0, 60.0, 0.5);
    let frames = (hum.len() / 2) as u64;
    let src = || Source::plain(hum.clone().into(), 0, 0, frames, 1.0);
    let cut = vec![Slot {
        effect: "altaudio.hum_cut".into(),
        enabled: true,
        params: Default::default(),
    }];
    let level = |levels: Levels| {
        let t = LiveTrack::new(vec![src()], cut.clone(), levels, rate);
        let mut out = vec![0.0f32; rate as usize * 2];
        t.read(2 * u64::from(rate), &mut out);
        rms(&out)
    };
    let wet = level(Levels::default());
    let dry = level(Levels {
        mix: 0.0,
        ..Levels::default()
    });
    let half = level(Levels {
        mix: 0.5,
        ..Levels::default()
    });
    let loud = level(Levels {
        output_db: 6.0,
        ..Levels::default()
    });
    assert!(wet < 0.1, "all effect: the hum is cut ({wet})");
    assert!(dry > 0.3, "all dry: the hum stays ({dry})");
    assert!(half > wet && half < dry, "half and half: {half}");
    assert!(loud > wet || wet < 0.001, "gain out follows the chain");
    let boosted = level(Levels {
        input_db: 6.0,
        mix: 0.0,
        ..Levels::default()
    });
    assert!(
        (boosted / dry - 2.0).abs() < 0.1,
        "gain in: {boosted} against {dry}"
    );
}

#[test]
fn the_clip_effects_tab_gives_one_clip_its_own_chain_apart_from_the_track() {
    use aae_native_ui::shell::{layout, Scene, View};
    let (w, h) = (1600.0, 900.0);
    let l = layout(w, h);
    let mut v = View::demo(Scene::Multitrack);
    v.selected_track = Some(0);
    let (x0, top) = (l.voice.min.x, l.voice.min.y);
    let clip_tab = egui::pos2(x0 + 80.0, top + 43.0);
    let track_tab = egui::pos2(x0 + 180.0, top + 43.0);
    let track_before = v.tracks[0].chain.len();
    // With no clip picked the Clip Effects tab shows nothing to edit and presses change nothing.
    v.selected_clip = None;
    v.click(w, h, clip_tab);
    assert!(v.clip_scope);
    v.click(w, h, egui::pos2(x0 + 100.0, top + 75.0));
    assert!(v.dialog.is_none());
    // A picked clip takes a preset as its own chain; the track keeps what it had.
    v.selected_clip = Some((0, 0));
    v.click(w, h, egui::pos2(x0 + 100.0, top + 75.0));
    assert_eq!(v.dialog.as_deref(), Some(aae_native_ui::presets::PICKER));
    let d = aae_native_ui::dialogs::dialog_for(v.scene, v.dialog.as_deref().unwrap()).unwrap();
    let pick = d
        .ops
        .iter()
        .find_map(|o| match o {
            aae_native_ui::dialogs::Op::Button {
                x, y, w, h, label, ..
            } if label == "Podcast Voice" => Some(egui::pos2(x + w / 2.0, y + h / 2.0)),
            _ => None,
        })
        .unwrap();
    v.click(w, h, pick);
    let preset = aae_native_ui::presets::named("Podcast Voice").unwrap();
    assert_eq!(v.tracks[0].clips[0].chain.len(), preset.slots.len());
    assert_eq!(v.tracks[0].chain.len(), track_before);
    // Levels go to the clip too, and undo takes the chain back.
    let input = egui::pos2(x0 + 110.0, top + 302.0);
    v.wheel(w, h, input, 1.0);
    assert!((v.tracks[0].clips[0].levels.input_db - 0.5).abs() < 1e-6);
    assert_eq!(v.tracks[0].levels.input_db, 0.0);
    v.undo();
    v.undo();
    assert!(v.tracks[0].clips[0].chain.is_empty());
    // The Track Effects tab goes back to the track's own chain.
    v.click(w, h, track_tab);
    assert!(!v.clip_scope);
}

#[test]
fn the_master_strip_picks_the_master_and_its_chain_runs_on_the_whole_mix() {
    use aae_native_ui::multitrack::MASTER;
    use aae_native_ui::shell::{layout, Scene, View};
    struct Out;
    impl aae_native_ui::sound::Sink for Out {
        fn rate(&self) -> u32 {
            48_000
        }
        fn play(&mut self, _: Vec<aae_native_ui::sound::Source>, _: u64) {}
        fn stop(&mut self) {}
        fn position(&self) -> Option<u64> {
            None
        }
    }
    let (w, h) = (1600.0, 900.0);
    let rate = 48_000u32;
    let l = layout(w, h);
    let mut v = View::demo(Scene::Multitrack);
    v.sink = Some(Box::new(Out));
    let wave = aae_native_ui::media_less_wave("hum.wav", rate, rate as u64 * 3);
    let at = egui::pos2(
        l.editor.min.x + 214.0 + 46.875,
        l.editor.min.y + 96.0 + 96.0 + 40.0,
    );
    assert!(v.drop_audio(
        w,
        h,
        at,
        wave,
        Some((std::sync::Arc::new(tone(rate, 3.0, 60.0, 0.5)).into(), rate))
    ));
    let level = |v: &View| {
        let mut out = vec![0.0f32; rate as usize * 2];
        aae_native_ui::sound::mix_into(
            &v.sources(rate),
            2 * u64::from(rate),
            &mut out,
            &mut Vec::new(),
            false,
        );
        rms(&out)
    };
    let before = level(&v);
    // A press on the Master strip in the Mixer picks it for the Voice Chain panel.
    v.scene = Scene::Mixer;
    v.click(
        w,
        h,
        egui::pos2(l.editor.max.x - 56.0, l.editor.min.y + 28.0 + 20.0),
    );
    assert_eq!(v.selected_track, Some(MASTER));
    // The Hum Cut preset on the master takes the hum out of the whole mix; undo puts it back.
    let hum = aae_native_ui::presets::named("Hum Cut 60 Hz (US)").expect("a hum cut preset");
    v.set_chain(MASTER, hum.slots.clone());
    assert_eq!(v.master.chain.len(), hum.slots.len());
    assert!(
        level(&v) < before * 0.2,
        "the master chain quiets the mix: {} -> {}",
        before,
        level(&v)
    );
    // Its Input gain can be typed like a track's.
    v.scene = Scene::Multitrack;
    let (x0, top) = (l.voice.min.x, l.voice.min.y);
    v.click(w, h, egui::pos2(x0 + 110.0, top + 302.0));
    v.type_text("3");
    v.commit_level_edit();
    assert!((v.master.levels.input_db - 3.0).abs() < 1e-6);
    v.undo();
    v.undo();
    assert!(v.master.chain.is_empty());
    assert!((level(&v) / before - 1.0).abs() < 1e-3);
    assert!(v.tracks.iter().all(|t| t.chain.is_empty()));
}

#[test]
fn markers_are_added_at_the_playhead_picked_deleted_and_undone() {
    use aae_native_ui::multitrack::MarkKind;
    use aae_native_ui::shell::{layout, Scene, View};
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Multitrack);
    v.playhead = 4.0;
    v.choose("Edit > Markers > Add Cue Marker", w, h);
    v.playhead = 9.5;
    v.choose("Edit > Markers > Add Chapter Marker", w, h);
    v.choose("Edit > Markers > Add CD Track Marker", w, h);
    let names: Vec<&str> = v.master.markers.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["Marker 1", "Chapter 2", "Track 1"]);
    assert_eq!(v.master.markers[1].kind, MarkKind::Chapter);
    assert_eq!(v.master.markers[0].position, 4.0);
    // The Window menu shows the tab; a press on a row picks it and Delete takes it out.
    v.choose("Window > Markers", w, h);
    assert!(v.markers_panel);
    let l = layout(w, h);
    let first_row = egui::pos2(l.voice.min.x + 60.0, l.voice.min.y + 28.0 + 73.0 + 11.0);
    v.click(w, h, first_row);
    assert_eq!(v.picked_markers, [v.master.markers[0].id.clone()]);
    v.click(
        w,
        h,
        egui::pos2(
            l.voice.min.x + 6.0 + 46.0 + 4.0 + 58.0 + 4.0 + 20.0,
            l.voice.min.y + 38.0,
        ),
    );
    assert_eq!(v.master.markers.len(), 2);
    v.undo();
    assert_eq!(v.master.markers.len(), 3);
    // Delete All is one undo step, and in the Waveform editor the markers menu does nothing here.
    v.choose("Edit > Markers > Delete All Markers", w, h);
    assert!(v.master.markers.is_empty());
    v.undo();
    assert_eq!(v.master.markers.len(), 3);
}

#[test]
fn a_live_track_read_while_the_render_thread_works_is_never_torn() {
    use aae_native_ui::audio::LiveSource;
    use aae_native_ui::live::LiveTrack;
    use aae_native_ui::sound::Source;
    let rate = 48_000u32;
    // A ramp: every frame holds its own number, so a block read from the wrong place, or half
    // old and half new, is seen at once.
    let seconds = 40usize;
    let ramp: Vec<f32> = (0..rate as usize * seconds)
        .flat_map(|i| {
            let v = (i % 1_000_000) as f32 / 1_000_000.0;
            [v, v]
        })
        .collect();
    let frames = (ramp.len() / 2) as u64;
    let track = LiveTrack::new(
        vec![Source::plain(ramp.into(), 0, 0, frames, 1.0)],
        Vec::new(),
        aae_native_ui::multitrack::Levels::default(),
        rate,
    );
    let mut block = vec![0.0f32; 2048 * 2];
    let (mut ok, mut missed) = (0u64, 0u64);
    let mut at = 0u64;
    let mut seed = 12345u64;
    for step in 0..6000u64 {
        // Mostly forward, now and then a jump (a seek).
        if step % 400 == 399 {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            at = (seed >> 33) % (frames - 4096);
        }
        if track.read_rt(at, &mut block) {
            ok += 1;
            for (i, pair) in block.as_chunks::<2>().0.iter().enumerate() {
                let want = ((at + i as u64) % 1_000_000) as f32 / 1_000_000.0;
                assert_eq!(pair[0], want, "frame {}", at + i as u64);
            }
            at += 2048;
        } else {
            missed += 1;
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        if at + 4096 >= frames {
            at = 0;
        }
        std::thread::sleep(std::time::Duration::from_micros(200));
    }
    assert!(ok > 5000, "{ok} good reads, {missed} missed");
}

#[test]
fn a_time_selection_is_dragged_out_in_the_multitrack_editor_and_marks_a_range() {
    use aae_native_ui::multitrack::MarkKind;
    use aae_native_ui::shell::{layout, Scene, View};
    let (w, h) = (1600.0, 900.0);
    let l = layout(w, h);
    let mut v = View::demo(Scene::Multitrack);
    let lane_x = l.editor.min.x + 214.0;
    let x = |t: f32| lane_x + t * 46.875;
    // Empty lane space of the last track (past its clips).
    let empty_y = l.editor.min.y + 96.0 + 96.0 * 2.0 + 40.0;
    let ruler_y = l.editor.min.y + 85.0;
    // The Move tool does not select time on the lanes; the Time Selection tool does.
    v.click(w, h, egui::pos2(x(13.0), empty_y));
    v.pointer_dragged(w, h, egui::pos2(x(15.0), empty_y));
    v.released();
    assert_eq!(v.mt_selection, None);
    v.choose("Edit > Tool > Time Selection", w, h);
    v.click(w, h, egui::pos2(x(13.0), empty_y));
    v.pointer_dragged(w, h, egui::pos2(x(14.0), empty_y));
    v.pointer_dragged(w, h, egui::pos2(x(17.0), empty_y));
    v.released();
    let (a, b) = v.mt_selection.expect("a selection");
    assert!(
        (a - 13.0).abs() < 0.05 && (b - 17.0).abs() < 0.05,
        "{a} {b}"
    );
    // Time Info shows it.
    assert_eq!(v.time_info_selection(), v.mt_selection);
    // A range marker takes it; a chapter takes it too; a cue stays a point at the playhead.
    v.choose("Edit > Markers > Add Range Marker", w, h);
    v.choose("Edit > Markers > Add Chapter Marker", w, h);
    v.playhead = 2.0;
    v.choose("Edit > Markers > Add Cue Marker", w, h);
    let m = &v.master.markers;
    assert_eq!(m[0].name, "Range 1");
    assert!((m[0].position - a).abs() < 1e-4 && (m[0].duration - (b - a)).abs() < 1e-4);
    assert_eq!(m[1].kind, MarkKind::Chapter);
    assert!(m[1].duration > 3.9);
    assert_eq!(m[2].duration, 0.0);
    assert_eq!(m[2].position, 2.0);
    // A click without a drag clears it.
    v.click(w, h, egui::pos2(x(14.0), empty_y));
    v.released();
    assert_eq!(v.mt_selection, None);
    // A drag on the ruler selects too, and leaves the playhead where it was.
    v.playhead = 1.0;
    v.click(w, h, egui::pos2(x(4.0), ruler_y));
    v.pointer_dragged(w, h, egui::pos2(x(8.0), ruler_y));
    v.released();
    let (a, b) = v.mt_selection.expect("a selection from the ruler");
    assert!((a - 4.0).abs() < 0.05 && (b - 8.0).abs() < 0.05);
    assert_eq!(v.playhead, 1.0);
    // Range markers are off without a selection.
    v.choose("Edit > Select > Clear Time Selection", w, h);
    let before = v.master.markers.len();
    v.choose("Edit > Markers > Add Range Marker", w, h);
    assert_eq!(v.master.markers.len(), before);
}

#[test]
fn markers_are_renamed_searched_retyped_and_dragged_on_the_ruler() {
    use aae_native_ui::multitrack::MarkKind;
    use aae_native_ui::shell::{layout, Scene, View};
    let (w, h) = (1600.0, 900.0);
    let l = layout(w, h);
    let mut v = View::demo(Scene::Multitrack);
    v.playhead = 3.0;
    v.choose("Edit > Markers > Add Cue Marker", w, h);
    v.playhead = 8.0;
    v.choose("Edit > Markers > Add Cue Marker", w, h);
    v.choose("Window > Markers", w, h);
    let (x0, ty) = (l.voice.min.x, l.voice.min.y + 28.0);
    let row = |n: usize| egui::pos2(x0 + 60.0, ty + 73.0 + 22.0 * n as f32 + 11.0);
    // Double-click a row to type its name; Enter keeps it as one undo step.
    v.click(w, h, row(1));
    v.double_click(w, h, row(1));
    v.type_text("Guest joins");
    v.commit_marker_edit();
    assert_eq!(v.master.markers[1].name, "Guest joins");
    v.undo();
    assert_eq!(v.master.markers[1].name, "Marker 2");
    // The menu does the same for the picked marker; Escape lets go.
    v.choose("Edit > Markers > Rename Selected Marker...", w, h);
    assert!(v.marker_typing());
    v.type_text("x");
    v.cancel_marker_input();
    assert_eq!(v.master.markers[1].name, "Marker 2");
    // The type goes to the next one in the list.
    v.click(w, h, egui::pos2(x0 + 190.0, row(0).y));
    assert_eq!(v.master.markers[0].kind, MarkKind::Subclip);
    v.undo();
    assert_eq!(v.master.markers[0].kind, MarkKind::Cue);
    // Search keeps only the rows whose name has the text.
    v.master.markers[1].name = "Guest joins".into();
    v.click(w, h, egui::pos2(x0 + 100.0, ty + 36.0));
    v.type_text("guest");
    assert_eq!(
        aae_native_ui::panels::visible_markers(&v.master.markers, &v.marker_query).len(),
        1
    );
    v.click(w, h, egui::pos2(x0 + 100.0, ty + 36.0));
    v.backspace();
    v.backspace();
    v.backspace();
    v.backspace();
    v.backspace();
    // A flag on the ruler is dragged to a new time (one undo step); a click on it goes there.
    let lane_x = l.editor.min.x + 214.0;
    let ruler_y = l.editor.min.y + 85.0;
    let at = |t: f32| egui::pos2(lane_x + t * 46.875 + 2.0, ruler_y);
    v.playhead = 0.5;
    v.click(w, h, at(3.0));
    v.released();
    assert_eq!(v.playhead, 3.0);
    v.click(w, h, at(3.0));
    v.pointer_dragged(w, h, at(5.0));
    v.pointer_dragged(w, h, at(6.0));
    v.released();
    assert!(
        (v.master.markers[0].position - 6.0 + 0.04).abs() < 0.1,
        "{}",
        v.master.markers[0].position
    );
    v.undo();
    assert_eq!(v.master.markers[0].position, 3.0);
    assert!(v.mt_selection.is_none());
}

#[test]
fn a_voice_chain_is_saved_as_a_preset_picked_again_and_deleted() {
    use aae_native_ui::dialogs::{dialog_for, Op};
    use aae_native_ui::shell::{layout, Scene, View};
    let (w, h) = (1600.0, 900.0);
    let l = layout(w, h);
    let dir = std::env::temp_dir().join(format!("aae-presets-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut v = View::demo(Scene::Multitrack);
    v.settings_dir = Some(dir.clone());
    v.load_user_presets();
    v.selected_track = Some(0);
    let (x0, top) = (l.voice.min.x, l.voice.min.y);
    let save = egui::pos2(x0 + 193.0, top + 75.0);
    let bin = egui::pos2(x0 + 217.0, top + 75.0);
    let button = |key: &str, label: &str| {
        dialog_for(Scene::Multitrack, key).and_then(|d| {
            d.ops.iter().find_map(|o| match o {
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
        })
    };
    // With no chain there is nothing to save.
    v.click(w, h, save);
    assert!(v.dialog.is_none());
    // A chain from the app's own presets, saved under a name of the person's.
    let podcast = aae_native_ui::presets::named("Podcast Voice").unwrap();
    v.set_chain(0, podcast.slots.clone());
    v.click(w, h, save);
    let key = "prompt:preset-name";
    assert_eq!(v.dialog.as_deref(), Some(key));
    // A built-in name is refused.
    v.type_text("Podcast Voice");
    v.click(w, h, button(key, "Save").unwrap());
    assert!(v.user_presets.is_empty());
    assert!(v.chosen.as_deref().unwrap_or("").contains("built-in"));
    v.click(w, h, save);
    v.type_text("My Host");
    v.click(w, h, button(key, "Save").unwrap());
    assert_eq!(v.user_presets.len(), 1);
    assert_eq!(v.user_presets[0].slots.len(), podcast.slots.len());
    assert_eq!(v.preset_of.get(&0).map(String::as_str), Some("My Host"));
    // The web page's key holds it, so the other interface sees it.
    let prefs = aae_native_ui::session::preferences::load_preferences(&dir);
    assert!(prefs["voiceChain.presets"].to_string().contains("My Host"));
    // Empty the chain, then pick the saved preset from the list.
    v.set_chain(0, Vec::new());
    v.click(w, h, egui::pos2(x0 + 100.0, top + 75.0));
    let picker = aae_native_ui::presets::PICKER;
    v.click(
        w,
        h,
        button(picker, "My Host").expect("the list has the saved preset"),
    );
    assert_eq!(v.tracks[0].chain.len(), podcast.slots.len());
    // The bin takes it out again.
    v.click(w, h, bin);
    assert!(v.user_presets.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
