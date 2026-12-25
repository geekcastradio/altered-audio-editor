// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Properties > Source Channels on a clip of a six-channel file, and Paste to New File with clips.
#![cfg(feature = "media")]

use aae_native_ui::audio::{Audio, MediaSrc};
use aae_native_ui::media::wave_data;
use aae_native_ui::shell::{Scene, View};
use egui::{Pos2, Rect};

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn view(dir: &std::path::Path, channels: u16) -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.clear_session();
    v.choose("View > Multitrack Editor", W, H);
    let path = dir.join("six.wav");
    let spec = hound::WavSpec {
        channels,
        sample_rate: 48_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut w = hound::WavWriter::create(&path, spec).unwrap();
    let pcm = vec![0.25f32; 48_000 * usize::from(channels)];
    pcm.iter().for_each(|s| w.write_sample(*s).unwrap());
    w.finalize().unwrap();
    let wave = wave_data(&path).unwrap();
    v.pending_src = Some(MediaSrc::File(path));
    v.insert_audio(
        false,
        wave,
        Some((Audio::from(vec![0.25f32; 96_000]), 48_000)),
    );
    v.choose_clips(&[(0, 0)]);
    v
}

fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("aae-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Presses what asks for `act` in Properties, scrolling down to it.
fn press(v: &mut View, act: &str) {
    v.show_panel("properties");
    let rect = v.dock.rect(W, H, "properties");
    v.small.scroll.remove("properties");
    for _ in 0..12 {
        let form = v.small_form("properties", rect);
        let mut y = rect.min.y + 24.0;
        while y < rect.max.y {
            let mut x = rect.min.x + 1.0;
            while x < rect.max.x {
                if form.hit(Pos2::new(x, y)).as_deref() == Some(act) {
                    let at = form.under(Pos2::new(x, y)).unwrap_or(Rect::NOTHING);
                    v.click(W, H, at.intersect(rect).center());
                    v.released();
                    return;
                }
                x += 4.0;
            }
            y += 4.0;
        }
        v.wheel(W, H, rect.center(), -2.0);
    }
    let form = v.small_form("properties", rect);
    panic!(
        "nothing asks for {act}: {rect:?} {:?} {:?} {:?}",
        form.words(),
        v.selected_clip,
        v.media
            .iter()
            .map(|m| m.as_ref().map(|w| w.channels))
            .collect::<Vec<_>>()
    );
}

fn sends(v: &View) -> Option<Vec<(f64, f64)>> {
    let mix = v.tracks[0].clips[0].more.mix.as_ref()?;
    Some(mix.iter().map(|s| (s.left, s.right)).collect())
}

#[test]
fn the_channels_of_a_file_are_sent_left_and_right() {
    let dir = folder("channels");
    let mut v = view(&dir, 6);
    press(&mut v, "number:send:0:right");
    v.small.typing.as_mut().unwrap().2 = "50".into();
    v.small_commit();
    let now = sends(&v).expect("it has a mix of its own");
    assert_eq!((now.len(), now[0], now[1]), (6, (1.0, 0.5), (0.0, 1.0)));
    press(&mut v, "mix:flip:0");
    assert_eq!(sends(&v).unwrap()[0], (-1.0, -0.5));
    v.choose_clips(&[(0, 0)]);
    press(&mut v, "list:mixes");
    let (_, from, rows) = v.small.list.clone().unwrap();
    let n = rows
        .iter()
        .position(|r| r.0 == "C alone, to both sides")
        .unwrap();
    let up = from.max.y + 4.0 + rows.len() as f32 * 20.0 > H;
    assert!(!rows.is_empty() && (up || n < rows.len()));
    v.small.list = None;
    assert_eq!(v.undo().as_deref(), Some("Source Channels"));
    assert_eq!(sends(&v).unwrap()[0], (1.0, 0.5));
    // It is what the session is saved with.
    let s = v.session_now().unwrap();
    let kept = s.tracks[0].clips[0].channel_mix.as_ref().unwrap();
    assert_eq!((kept.sends[0].left, kept.sends[0].right), (1.0, 0.5));
    v.choose_clips(&[(0, 0)]);
    press(&mut v, "mix:reset");
    assert!(sends(&v).is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn copied_clips_make_a_new_file() {
    let dir = folder("newfile");
    let mut v = view(&dir, 2);
    v.copy_clips();
    let tracks = v.tracks.clone();
    v.choose("Edit > Paste to New File", W, H);
    v.wait_bounce();
    assert!(v.scene == Scene::Waveform, "{:?}", v.chosen);
    assert_eq!(v.wave.name, "Untitled");
    assert_eq!(v.wave.length, 48_000);
    v.choose("View > Multitrack Editor", W, H);
    assert!(v.tracks == tracks);
    std::fs::remove_dir_all(&dir).unwrap();
}
