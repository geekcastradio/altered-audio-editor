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

/// Where the control of the Voice Chain panel that does `act` is.
fn part(v: &aae_native_ui::shell::View, act: &str) -> egui::Pos2 {
    use aae_native_ui::chain_panel::ID;
    let form = v.small_form(ID, v.dock.rect(1600.0, 900.0, ID));
    let b = form
        .hits_of(act)
        .unwrap_or_else(|| panic!("no {act} in the panel"));
    b.center()
}

/// Types a level in the Voice Chain panel.
fn type_level(v: &mut aae_native_ui::shell::View, key: &str, text: &str) {
    let at = part(v, &format!("number:{key}"));
    v.click(1600.0, 900.0, at);
    v.type_text(text);
    v.small_commit();
}

fn rms(a: &[f32]) -> f32 {
    (a.iter().map(|x| x * x).sum::<f32>() / a.len().max(1) as f32).sqrt()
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
    // It joins the chain the file is heard through, with its window open; the file changes when
    // the chain is applied.
    assert!(v.fx.is_some());
    assert!((rms(&heard(&v)[rate as usize * 2..]) / before - 1.0).abs() < 1e-3);
    v.apply_wave_chain();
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

#[test]
fn an_effects_menu_item_in_the_multitrack_adds_to_the_tracks_chain() {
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
    v.selected_track = Some(1);
    v.choose("Effects > EQ and Filters > Hum Cut", w, h);
    let names: Vec<_> = v.tracks[1]
        .chain
        .iter()
        .map(|s| s.effect.as_str())
        .collect();
    assert_eq!(names, ["altaudio.hum_cut"], "{:?}", v.chosen);
    v.undo();
    assert!(v.tracks[1].chain.is_empty());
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
    // An empty slot opens the effects by family; Hum Cut goes there and its window opens.
    let at = part(&v, "slot:2");
    v.click(w, h, at);
    let menu = v.context.as_ref().expect("the menu of the slot");
    assert_eq!(menu.target, "voice-slot");
    v.context = None;
    v.context_act("slot:use:altaudio.hum_cut", w, h);
    assert_eq!(v.slot_place(0), Some(2), "it sits where it was put");
    assert!(v.fx.is_some());
    v.close_fx();
    assert_eq!(v.tracks[track].chain.len(), 1);
    assert_eq!(v.tracks[track].chain[0].effect, "altaudio.hum_cut");
    // The track now plays through its chain, as it goes.
    assert!(
        level(&v) < before * 0.2,
        "the processed clip is quiet: {} -> {}",
        before,
        level(&v)
    );
    // Its power button turns the slot off (the clip plays as it was), and on again.
    let number = part(&v, "on:0");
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
    // The power under the slots is the whole chain's.
    v.redo();
    let power = part(&v, "power:");
    v.click(w, h, power);
    assert!(!v.tracks[track].levels.on && v.tracks[track].chain[0].enabled);
    assert!((level(&v) / before - 1.0).abs() < 1e-3);
    v.undo();
    // A slot picked and Delete takes it out.
    let slot = part(&v, "slot:2");
    v.click(w, h, slot);
    v.released();
    assert!(v.fx.is_some(), "its settings open");
    v.close_fx();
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
        preset: None,
        ..Default::default()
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
    use aae_native_ui::shell::{Scene, View};
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Multitrack);
    v.selected_track = Some(0);
    // The Presets box opens the list; a preset becomes the track's chain and levels.
    let at = part(&v, "presets:");
    v.click(w, h, at);
    assert_eq!(
        v.context.as_ref().map(|c| c.target.as_str()),
        Some("vc-presets")
    );
    v.context = None;
    v.context_act("vc:pick:Podcast Voice", w, h);
    let preset = aae_native_ui::presets::named("Podcast Voice").unwrap();
    assert_eq!(v.tracks[0].chain.len(), preset.slots.len());
    assert_eq!(v.tracks[0].chain[0].params, preset.slots[0].params);
    assert_eq!(
        v.preset_of.get(&0).map(String::as_str),
        Some("Podcast Voice")
    );
    // The wheel over the Input box moves the gain half a dB at a time; a press puts it back.
    let input = part(&v, "number:input");
    v.wheel(w, h, input, 1.0);
    v.wheel(w, h, input, 1.0);
    assert!((v.tracks[0].levels.input_db - 1.0).abs() < 1e-6);
    // Double-clicking the dial beside the box puts it back to 0 dB.
    let dial = part(&v, "knob:input");
    v.double_click(w, h, dial);
    v.released();
    assert_eq!(v.tracks[0].levels.input_db, 0.0);
    // A press on the box lets a number be typed: Enter sets it as one undo step, Escape keeps the old.
    let steps = v.history.snapshot().entries.len();
    v.click(w, h, input);
    v.type_text("-6.5");
    v.small_commit();
    assert!((v.tracks[0].levels.input_db + 6.5).abs() < 1e-6);
    assert_eq!(v.history.snapshot().entries.len(), steps + 1);
    v.click(w, h, input);
    v.type_text("99");
    v.backspace();
    v.type_text("x");
    v.small_cancel();
    assert!((v.tracks[0].levels.input_db + 6.5).abs() < 1e-6);
    // A click elsewhere commits what was typed; the value is held to +-24 dB; text that is not a
    // number changes nothing.
    type_level(&mut v, "output", "40");
    assert!((v.tracks[0].levels.output_db - 24.0).abs() < 1e-6);
    v.click(w, h, input);
    v.type_text("-");
    v.small_commit();
    assert!((v.tracks[0].levels.input_db + 6.5).abs() < 1e-6);
    v.double_click(w, h, dial);
    let dial = part(&v, "knob:output");
    v.double_click(w, h, dial);
    assert_eq!(v.tracks[0].levels.output_db, 0.0);
    // The Mix slider follows a drag and is one undo step.
    let before = v.history.snapshot().entries.len();
    let middle = part(&v, "knob:mix");
    v.click(w, h, middle + egui::vec2(20.0, 0.0));
    v.pointer_dragged(w, h, middle);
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
    let (first, third) = (part(&v, "slot:0"), part(&v, "slot:2"));
    v.click(w, h, first);
    v.pointer_dragged(w, h, third);
    v.last_at = Some(third);
    v.released();
    let after: Vec<String> = v.tracks[0].chain.iter().map(|s| s.effect.clone()).collect();
    // The others stay in their slots, and the one that was there moves down.
    assert_eq!(
        after[..3],
        [&names[1], &names[0], &names[2]].map(String::clone)
    );
    let at = |n| v.slot_place(n);
    assert_eq!([at(0), at(1), at(2)], [Some(1), Some(2), Some(3)]);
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
        preset: None,
        ..Default::default()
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
    use aae_native_ui::shell::{Scene, View};
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Multitrack);
    v.selected_track = Some(0);
    let (clip_tab, track_tab) = (part(&v, "tab:clip"), part(&v, "tab:track"));
    let track_before = v.tracks[0].chain.len();
    // With no clip picked the Clip Effects tab shows nothing to edit and presses change nothing.
    v.selected_clip = None;
    v.click(w, h, clip_tab);
    assert!(v.clip_scope);
    let rect = v.dock.rect(w, h, aae_native_ui::chain_panel::ID);
    let form = v.small_form(aae_native_ui::chain_panel::ID, rect);
    assert!(form.hits_of("presets:").is_none());
    // A picked clip takes a preset as its own chain; the track keeps what it had.
    v.selected_clip = Some((0, 0));
    let at = part(&v, "presets:");
    v.click(w, h, at);
    v.context = None;
    v.context_act("vc:pick:Podcast Voice", w, h);
    let preset = aae_native_ui::presets::named("Podcast Voice").unwrap();
    assert_eq!(v.tracks[0].clips[0].chain.len(), preset.slots.len());
    assert_eq!(v.tracks[0].chain.len(), track_before);
    // Levels go to the clip too, and undo takes the chain back.
    let input = part(&v, "number:input");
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
    type_level(&mut v, "input", "3");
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
    assert!(v.dock.is_front("markers"));
    let l = layout(w, h);
    let first_row = egui::pos2(l.markers.min.x + 60.0, l.markers.min.y + 28.0 + 73.0 + 11.0);
    v.click(w, h, first_row);
    assert_eq!(v.picked_markers, [v.master.markers[0].id.clone()]);
    v.click(
        w,
        h,
        egui::pos2(
            l.markers.min.x + 6.0 + 46.0 + 4.0 + 58.0 + 4.0 + 20.0,
            l.markers.min.y + 38.0,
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
    // They stand in order of time, the cue at 2 seconds first.
    let mut m: Vec<_> = v.master.markers.iter().collect();
    m.rotate_left(1);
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
    // A drag on the ruler moves the playhead, as on the web's ruler.
    v.playhead = 1.0;
    v.click(w, h, egui::pos2(x(4.0), ruler_y));
    v.pointer_dragged(w, h, egui::pos2(x(8.0), ruler_y));
    v.released();
    assert_eq!(v.mt_selection, None);
    assert!((v.playhead - 8.0).abs() < 0.05, "{}", v.playhead);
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
    let rect = v.dock.rect(w, h, "markers");
    let id = |v: &View, n: usize| v.master.markers[n].id.clone();
    let on = |v: &View, act: String| {
        let b = v.small_form("markers", rect).hits_of(&act);
        b.unwrap_or_else(|| panic!("nothing does {act}")).center()
    };
    // A press picks the marker and goes there.
    let first = on(&v, format!("name:{}", id(&v, 0)));
    v.click(w, h, first);
    v.released();
    assert_eq!(v.playhead, 3.0);
    // Double-click its name to type another; Enter keeps it as one undo step.
    let name = on(&v, format!("name:{}", id(&v, 1)));
    v.click(w, h, name);
    v.double_click(w, h, name);
    v.type_text("Guest joins");
    v.small_commit();
    assert_eq!(v.master.markers[1].name, "Guest joins");
    v.undo();
    assert_eq!(v.master.markers[1].name, "Marker 2");
    // The menu does the same for the picked marker; Escape lets go.
    v.choose("Edit > Markers > Rename Selected Marker...", w, h);
    assert!(v.editing_text());
    v.type_text("x");
    v.small_cancel();
    assert_eq!(v.master.markers[1].name, "Marker 2");
    // Its type is picked from a list.
    let kind = format!("list:kind:{}", id(&v, 0));
    v.shift = true;
    while on(&v, kind.clone()).x > rect.max.x - 10.0 {
        v.wheel(w, h, rect.center(), -1.0);
    }
    v.shift = false;
    let kind = on(&v, kind);
    v.click(w, h, kind);
    let from = v.small.list.as_ref().unwrap().1;
    v.click(
        w,
        h,
        egui::pos2(from.min.x + 10.0, from.max.y + 2.0 + 20.0 * 1.5),
    );
    assert_eq!(v.master.markers[0].kind, MarkKind::Subclip);
    v.undo();
    assert_eq!(v.master.markers[0].kind, MarkKind::Cue);
    // Search keeps only the rows whose name has the text.
    v.master.markers[1].name = "Guest joins".into();
    let search = on(&v, "words:query".into());
    v.click(w, h, search);
    v.type_text("guest");
    assert_eq!(v.listed_markers(), ["Guest joins"]);
    v.click(w, h, search);
    for _ in 0..5 {
        v.backspace();
    }
    assert_eq!(v.listed_markers().len(), 2);
    v.small_commit();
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
    use aae_native_ui::shell::{Scene, View};
    let (w, h) = (1600.0, 900.0);
    let dir = std::env::temp_dir().join(format!("aae-presets-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut v = View::demo(Scene::Multitrack);
    v.settings_dir = Some(dir.clone());
    v.load_user_presets();
    v.selected_track = Some(0);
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
    let rect = v.dock.rect(w, h, aae_native_ui::chain_panel::ID);
    let form = v.small_form(aae_native_ui::chain_panel::ID, rect);
    assert!(form.hits_of("save:").is_none());
    // A chain from the app's own presets, saved under a name of the person's.
    let podcast = aae_native_ui::presets::named("Podcast Voice").unwrap();
    v.set_chain(0, podcast.slots.clone());
    let save = part(&v, "save:");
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
    v.context_act("vc:pick:My Host", w, h);
    assert_eq!(v.tracks[0].chain.len(), podcast.slots.len());
    // The bin takes it out again.
    let bin = part(&v, "delete:");
    v.click(w, h, bin);
    assert_eq!(
        v.context.as_ref().map(|c| c.target.as_str()),
        Some("vc-delete")
    );
    v.context_act("vc:gone:My Host", w, h);
    assert!(v.user_presets.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_preset_of_one_effect_is_added_and_a_star_and_a_pack_are_kept() {
    use aae_native_ui::chain_panel::Want;
    use aae_native_ui::shell::{Scene, View};
    let (w, h) = (1600.0, 900.0);
    let dir = std::env::temp_dir().join(format!("aae-pack-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = View::demo(Scene::Multitrack);
    v.settings_dir = Some(dir.clone());
    v.selected_track = Some(0);
    v.context_act("vc:pick:Podcast Voice", w, h);
    let n = v.tracks[0].chain.len();
    v.context_act("vc:pick:Hum Cut 60 Hz (US)", w, h);
    assert_eq!(v.tracks[0].chain.len(), n + 1, "it joins the chain");
    let star = part(&v, "star:");
    v.click(w, h, star);
    assert_eq!(v.vc.stars, ["Hum Cut 60 Hz (US)"]);
    if let Ok(to) = std::env::var("SHOT") {
        v.pointer_moved(part(&v, "slot:7"));
        let c = aae_native_ui::render_view(1600, 900, 1.0, &v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(std::path::Path::new(&to).join("vc.png"), png).unwrap();
    }
    // A pack of presets goes to a file and comes back in another place.
    let slots = v.tracks[0].chain.clone();
    aae_native_ui::presets::save_user(&dir, "Mine", &slots, Default::default()).unwrap();
    let pack = dir.join("pack.json");
    v.chain_file(Want::Save, &pack);
    assert_eq!(v.chosen.as_deref(), Some("Exported 1 preset."));
    let other = dir.join("other");
    std::fs::create_dir_all(&other).unwrap();
    let mut again = View::demo(Scene::Multitrack);
    again.settings_dir = Some(other);
    again.chain_file(Want::Load, &pack);
    assert_eq!(again.user_presets.len(), 1);
    again.chain_file(Want::Load, &pack);
    let said = again.chosen.as_deref();
    assert_eq!(said, Some("Everything in that pack is already here."));
    let mut kept = View::demo(Scene::Multitrack);
    kept.settings_dir = Some(dir.clone());
    kept.chain_kept();
    assert_eq!(kept.vc.stars, v.vc.stars);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The open file's chain has its levels in and out, as heard at the playhead.
#[test]
fn a_live_file_tells_the_levels_going_into_and_out_of_its_chain() {
    use aae_native_ui::audio::LiveSource;
    let pcm: aae_native_ui::audio::Audio = vec![0.5f32; 48_000 * 2].into();
    let clip = aae_native_ui::sound::Source::plain(pcm, 0, 0, 48_000, 1.0);
    let levels = aae_native_ui::multitrack::Levels {
        output_db: -6.0,
        ..Default::default()
    };
    let live = aae_native_ui::live::LiveTrack::new(vec![clip], vec![], levels, 48_000);
    let [l, r, out_l, out_r] = live.peaks(100, 1_000).expect("it is at hand");
    assert!((l - 0.5).abs() < 1e-4 && (r - 0.5).abs() < 1e-4);
    assert!((out_l - 0.2506).abs() < 1e-3 && (out_r - 0.2506).abs() < 1e-3);
    assert!(live.peaks(1_000, 1_000).is_none());
}

#[test]
fn pre_render_is_a_switch_that_is_saved_and_undone() {
    use aae_native_ui::shell::{Scene, View};
    let mut v = View::demo(Scene::Multitrack);
    v.size = (1600.0, 900.0);
    v.dock.show("voice-chain");
    v.selected_track = Some(0);
    v.selected_clip = None;
    let at = part(&v, "bake:");
    v.click(1600.0, 900.0, at);
    v.released();
    assert!(v.tracks[0].row.pre_render);
    assert!(v.tracks.iter().skip(1).all(|t| !t.row.pre_render));
    let undo = v.history.snapshot().undo_label;
    assert_eq!(undo.as_deref(), Some("Pre-render Track"));
    let hint = v.hint_at(1600.0, 900.0, at).expect("a tooltip");
    assert!(hint.contains("Pre-render is on"), "{hint}");
    v.click(1600.0, 900.0, at);
    v.released();
    assert!(!v.tracks[0].row.pre_render);
}

#[test]
fn effects_go_after_the_fader_and_stay_there_through_a_preset() {
    use aae_native_ui::multitrack::Slot;
    use aae_native_ui::shell::{Scene, View};
    let mut v = View::demo(Scene::Multitrack);
    v.size = (1600.0, 900.0);
    v.dock.show("voice-chain");
    v.selected_track = Some(0);
    v.selected_clip = None;
    let at = part(&v, "fader:");
    v.click(1600.0, 900.0, at);
    v.released();
    assert!(v.tracks[0].levels.after);
    let undo = v.history.snapshot().undo_label;
    assert_eq!(undo.as_deref(), Some("Effects After the Fader"));
    let hint = v.hint_at(1600.0, 900.0, at).expect("a tooltip");
    assert!(hint.starts_with("Effects after the fader"), "{hint}");
    // Another chain in its place stays on that side.
    v.set_chain(0, vec![Slot::default()]);
    v.set_levels(0, Default::default());
    assert!(v.tracks[0].levels.after);
    v.click(1600.0, 900.0, at);
    v.released();
    assert!(!v.tracks[0].levels.after);
}
