// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Capture Noise Print, and the .sesx copy of a session.
#![cfg(feature = "media")]

use aae_native_ui::audio::{Audio, MediaSrc};
use aae_native_ui::shell::{Scene, View};
use aae_native_ui::waveedit::wave_data;

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn hiss(frames: usize) -> Vec<f32> {
    let mut n = 1u32;
    (0..frames)
        .flat_map(|_| {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            [((n >> 16) as f32 / 65_536.0 - 0.5) * 0.02; 2]
        })
        .collect()
}

fn session() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.clear_session();
    v.scene = Scene::Multitrack;
    let pcm = hiss(96_000);
    let wave = wave_data("hiss", &pcm, 48_000, 2);
    let audio = Audio::from(pcm);
    v.pending_src = Some(MediaSrc::Audio(audio.clone(), "hiss".into()));
    v.insert_audio(false, wave, Some((audio, 48_000)));
    v
}

#[test]
fn a_noise_print_goes_in_the_chain_and_a_second_one_replaces_it() {
    let mut v = session();
    let t = v.selected_track.unwrap();
    v.choose("Effects > Capture Noise Print", W, H);
    assert!(v.tracks[t].chain.is_empty(), "nothing is selected yet");
    for _ in 0..2 {
        v.mt_selection = Some((0.2, 1.5));
        v.choose("Effects > Capture Noise Print", W, H);
        assert_eq!(v.tracks[t].chain.len(), 1, "{:?}", v.chosen);
    }
    let s = &v.tracks[t].chain[0];
    assert_eq!(s.effect, "altaudio.noise_print");
    assert!((s.params["printlen"] - 1.3).abs() < 0.02);
    // In a file: the print takes the hiss down.
    let pcm = hiss(96_000);
    v.scene = Scene::Waveform;
    v.add_file(wave_data("h", &pcm, 48_000, 2));
    let wave = v.wave.clone();
    v.open_audio(&wave, Audio::from(pcm), 48_000);
    v.selection = Some((0.0, 60_000.0));
    v.choose("Effects > Capture Noise Print", W, H);
    let rms = |v: &View| {
        let p = v.wave_doc.as_ref().unwrap().render_all();
        (p.iter().map(|x| x * x).sum::<f32>() / p.len() as f32).sqrt()
    };
    let before = rms(&v);
    v.selection = None;
    v.apply_wave_chain();
    assert!(rms(&v) < before * 0.5, "{before} to {}", rms(&v));
}

#[test]
fn a_session_is_written_as_sesx_once_its_audio_is_in_files() {
    let dir = std::env::temp_dir().join(format!("aae-sesx-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = session();
    let out = dir.join("show.sesx");
    v.export_sesx(&out);
    assert!(!out.exists() && v.chosen.as_deref().unwrap().contains("Save the session"));
    // The clip's audio in a file of its own.
    let wav = dir.join("hiss.wav");
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 48_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut w = hound::WavWriter::create(&wav, spec).unwrap();
    hiss(96_000)
        .iter()
        .for_each(|s| w.write_sample(*s).unwrap());
    w.finalize().unwrap();
    for (_, s) in &mut v.media_src {
        *s = MediaSrc::File(wav.clone());
    }
    v.export_sesx(&out);
    let text = std::fs::read_to_string(&out).unwrap_or_default();
    assert!(text.contains("hiss.wav"), "{:?}", v.chosen);
    assert!(v.chosen.as_deref().unwrap().contains("1 clip"));
    let _ = std::fs::remove_dir_all(&dir);
}
