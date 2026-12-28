// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The format controls the export and package dialogs share: format, a starting point, sample
//! rate, channels, bit depth and dither, then the format's own settings. They sit in columns, each
//! under its name, as on the web page.

use crate::form::{Face, Form};
use crate::output_format::{self as of, Kind as Format, OutputFormat, Resample};
use crate::theme::*;

/// The Format list, in its order, and what each is for.
pub const FORMATS: [(Format, &str, &str); 9] = [
    (Format::Wav, "WAV", "Uncompressed and exact. The best choice for a master you will keep editing, and what most editors and broadcast systems expect. Files are large."),
    (Format::Flac, "FLAC (lossless, smaller)", "Lossless compression: it sounds identical to WAV and takes about half the space. Good for archives and masters. Not every podcast host accepts it."),
    (Format::Mp3, "MP3", "The format podcast hosts and players all accept. Lossy, so keep a WAV or FLAC master. 128 kbps is plenty for speech, 192 for music."),
    (Format::M4a, "M4A (AAC)", "AAC in an M4A file. Sounds better than MP3 at the same size and works in Apple Podcasts and most players. Lossy. Chapters and artwork are supported."),
    (Format::Aiff, "AIFF", "Uncompressed like WAV, in the form Apple software and many studios use. 16 or 24 bit, up to 4 GB. It carries no chapters or tags here. Pick WAV unless a system asks for AIFF."),
    (Format::Caf, "CAF", "Apple's Core Audio Format: uncompressed 16 or 24 bit PCM with no 4 GB limit. It carries no chapters or tags here. Pick WAV unless a system asks for CAF."),
    (Format::Aac, "AAC (raw .aac stream)", "A bare AAC stream with no wrapper (.aac). Few podcast tools want this: it has no tags or chapters. Pick M4A unless a system asks for .aac."),
    (Format::Ogg, "Ogg Vorbis", "Vorbis in an Ogg file. Free of patents and smaller than MP3 at the same quality, but Apple's apps do not play it. Good for games, wikis and Linux. Lossy. Chapters, tags and artwork are supported."),
    (Format::Opus, "Opus", "The best sound at small sizes: 48 kbps is plenty for one voice. Always 48 kHz. Many players take it, but most podcast hosts still want MP3. Lossy. Chapters, tags and artwork are supported."),
];
const QUALITY: [(Resample, &str); 4] = [
    (Resample::Draft, "Draft (fastest)"),
    (Resample::Good, "Good"),
    (Resample::Best, "Best (default)"),
    (Resample::Highest, "Highest (slowest)"),
];
const DITHER: [(Option<of::DitherKind>, &str); 4] = [
    (Some(of::DitherKind::Triangular), "Triangular (standard)"),
    (Some(of::DitherKind::Rectangular), "Rectangular (quietest)"),
    (Some(of::DitherKind::Gaussian), "Gaussian (most natural)"),
    (None, "None"),
];
const AMOUNTS: [(f64, &str); 4] = [
    (0.5, "Half (0.5 step)"),
    (1.0, "Standard (1 step)"),
    (1.5, "More (1.5 steps)"),
    (2.0, "Most (2 steps)"),
];
const SHAPING: [(of::Shaping, &str); 3] = [
    (of::Shaping::None, "None"),
    (of::Shaping::Light, "Light"),
    (of::Shaping::Strong, "Strong"),
];
/// Name, rate, channels, bit depth.
const PRESETS: [(&str, u32, u8, u32); 7] = [
    ("CD audio (44.1 kHz, 16-bit stereo)", 44_100, 2, 16),
    ("Podcast mono (44.1 kHz, 16-bit)", 44_100, 1, 16),
    ("Podcast stereo (44.1 kHz, 16-bit)", 44_100, 2, 16),
    ("Video and broadcast (48 kHz, 24-bit)", 48_000, 2, 24),
    ("High resolution (96 kHz, 24-bit)", 96_000, 2, 24),
    ("Voice only (22.05 kHz mono, 16-bit)", 22_050, 1, 16),
    ("Telephone (8 kHz mono, 16-bit)", 8_000, 1, 16),
];

/// Which of the controls a dialog shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parts {
    All,
    Type,
    Settings,
}

fn rate_name(kind: Format, r: u32) -> String {
    let over = kind == Format::Mp3 && f64::from(r) > of::MP3_MAX_RATE;
    let k = f64::from(r) / 1000.0;
    format!("{k} kHz{}", if over { " (MP3 uses 48 kHz)" } else { "" })
}

fn kbps_name(b: u32, high: &str) -> String {
    match b {
        128 => format!("{b} kbps (spoken word)"),
        192 => format!("{b} kbps ({high})"),
        _ => format!("{b} kbps"),
    }
}

fn vorbis_name(q: u32) -> String {
    let kbps = of::VORBIS_KBPS[(q as usize).min(10)];
    format!("{q} (about {kbps} kbps)")
}

fn opus_name(b: u32) -> String {
    match b {
        48 => format!("{b} kbps (one voice)"),
        96 => format!("{b} kbps (voices and music)"),
        160 => format!("{b} kbps (music)"),
        _ => format!("{b} kbps"),
    }
}

fn quality_name(q: u32) -> String {
    match q {
        0 => "0 (best, largest)".into(),
        9 => "9 (smallest)".into(),
        _ => q.to_string(),
    }
}

fn level_name(q: u32) -> String {
    match q {
        0 => "0 (fastest, largest)".into(),
        5 => "5 (default)".into(),
        8 => "8 (slowest, smallest)".into(),
        _ => q.to_string(),
    }
}

pub fn label(kind: Format) -> (&'static str, &'static str) {
    let at = FORMATS.iter().find(|x| x.0 == kind);
    at.map_or(("", ""), |x| (x.1, x.2))
}

/// The controls: name, what is chosen, the list it opens, and whether it can be used.
type Cell = (&'static str, String, &'static str, bool);

fn cells(v: &OutputFormat, same: &str, parts: Parts) -> Vec<Cell> {
    let mut out: Vec<Cell> = Vec::new();
    if parts != Parts::Settings {
        let rate = v.sample_rate.map_or(same.into(), |r| rate_name(v.kind, r));
        out.push(("Sample rate", rate, "list:rate", true));
        let ch = match v.channels {
            Some(1) => "Mono",
            Some(_) => "Stereo",
            None => same,
        };
        out.push(("Channels", ch.into(), "list:channels", true));
        if v.sample_rate.is_some() {
            let shown = QUALITY.iter().find(|q| q.0 == v.resample_quality);
            let shown = shown.map_or("", |q| q.1).to_string();
            out.push(("Resample quality", shown, "list:quality", true));
        }
        let depths = of::depths_for(v.kind);
        if !depths.is_empty() {
            let shown = v
                .bit_depth
                .and_then(|d| depths.iter().find(|x| x.0 == d))
                .map_or(same, |d| d.1);
            out.push(("Bit depth", shown.into(), "list:depth", true));
        }
        if dithers(v) {
            let kind = v.dither.then_some(v.dither_kind);
            let shown = DITHER.iter().find(|d| d.0 == kind).map_or("", |d| d.1);
            out.push(("Dither", shown.into(), "list:dither", true));
            let shown = AMOUNTS.iter().find(|a| a.0 == v.dither_amount);
            let shown = shown.map_or("", |d| d.1).to_string();
            out.push(("Dither amount", shown, "list:amount", v.dither));
            let shown = SHAPING.iter().find(|a| a.0 == v.noise_shaping);
            let shown = shown.map_or("", |d| d.1).to_string();
            out.push(("Noise shaping", shown, "list:shaping", true));
        }
    }
    if parts != Parts::Type {
        match v.kind {
            Format::Mp3 => {
                let mode = if v.mp3_vbr { "Variable" } else { "Constant" };
                out.push(("Bit rate", mode.into(), "list:mode", true));
                out.push(match v.mp3_vbr {
                    true => ("Quality", quality_name(v.mp3_quality), "list:vbr", true),
                    false => (
                        "Kbps",
                        kbps_name(v.mp3_bitrate, "common"),
                        "list:kbps",
                        true,
                    ),
                });
            }
            Format::M4a | Format::Aac => {
                let b = kbps_name(v.aac_bitrate, "music");
                out.push(("Kbps", b, "list:aac", true));
            }
            Format::Ogg => {
                let q = vorbis_name(v.vorbis_quality);
                out.push(("Quality", q, "list:vorbis", true));
            }
            Format::Opus => out.push(("Kbps", opus_name(v.opus_bitrate), "list:opus", true)),
            Format::Flac => out.push(("Compression", level_name(v.flac_level), "list:level", true)),
            _ => {}
        }
    }
    out
}

/// The format's own choices as Output Settings shows them, without names: what is chosen and the
/// list it opens.
pub fn own(v: &OutputFormat) -> Vec<(String, &'static str)> {
    let all = cells(v, "", Parts::Settings);
    let word = |name: &str, shown: String| match (name, shown.as_str()) {
        ("Bit rate", _) => format!("{shown} bit rate"),
        ("Quality" | "Compression", _) => format!("{name} {shown}"),
        _ => shown,
    };
    all.into_iter()
        .map(|(name, shown, act, _)| (word(name, shown), act))
        .collect()
}

/// Dither only matters when the file has fewer bits than the audio can carry.
fn dithers(v: &OutputFormat) -> bool {
    !of::depths_for(v.kind).is_empty() && v.bit_depth != Some(32)
}

/// The controls and the notes under them. `same` is what keeping the source's value is called.
pub fn body(v: &OutputFormat, same: &str, parts: Parts, free: bool, f: &mut Form) {
    let columns = ((f.width() + 10.0) / 128.0).floor().max(1.0);
    let wide = (f.width() - (columns - 1.0) * 10.0) / columns;
    if parts == Parts::All {
        let b = f.at(0.0, wide, 16.0);
        f.text(b, "Format", FONT_SIZE, TEXT_DIM, Face::Plain);
        f.y += 19.0;
        let b = f.at(0.0, wide, 24.0);
        f.pick(b, label(v.kind).0, free, "list:format");
        f.y += 32.0;
    }
    if parts != Parts::Settings {
        let b = f.at(0.0, f.width(), 16.0);
        f.text(b, "Preset", FONT_SIZE, TEXT_DIM, Face::Plain);
        f.y += 19.0;
        let b = f.at(0.0, f.width(), 24.0);
        f.pick(b, "Pick a starting point\u{2026}", free, "list:preset");
        f.y += 32.0;
    }
    let all = cells(v, same, parts);
    let rows = all.chunks(columns as usize).count();
    for row in all.chunks(columns as usize) {
        for (i, (name, shown, act, on)) in row.iter().enumerate() {
            let x = i as f32 * (wide + 10.0);
            let b = f.at(x, wide, 16.0);
            f.text(b, name, FONT_SIZE, TEXT_DIM, Face::Plain);
            let b = f.at(x, wide, 24.0).translate(egui::vec2(0.0, 19.0));
            f.pick(b, shown, *on && free, act);
        }
        f.y += 51.0;
    }
    if rows > 0 {
        f.y += 2.0;
    }
    if parts != Parts::Settings && dithers(v) && (v.dither || v.noise_shaping != of::Shaping::None)
    {
        f.fine("Dither adds a whisper of noise when going to fewer bits so quiet fades stay smooth. Noise shaping tucks the rounding noise up where the ear hears it least; use Light first, Strong only for very quiet material.");
    }
    const AAC: &str = "AAC is written at 44.1 or 48 kHz, mono or stereo, using the encoder built into Windows or, on other systems, one built into this app.";
    match (v.kind, v.bit_depth) {
        (Format::Wav, Some(4)) if parts != Parts::Settings => f.fine("4-bit ADPCM is lossy and about a quarter the size of 16-bit. Good for phone systems and voice prompts, not for masters."),
        (Format::Wav, Some(8)) if parts != Parts::Settings => f.fine("8-bit has audible hiss on quiet passages. Use it only when a system asks for it."),
        (Format::Flac, _) if parts != Parts::Type => f.fine("Every compression level is lossless: the samples are identical. Higher levels make the file a little smaller and take longer to write."),
        (Format::Mp3, _) if parts == Parts::All => f.fine("MP3 is lossy: fine for publishing, but keep a WAV or FLAC master for editing."),
        (Format::M4a | Format::Aac, _) if parts == Parts::All => {
            f.fine(&format!("AAC is lossy: fine for publishing, but keep a WAV or FLAC master for editing. {AAC}"));
        }
        (Format::M4a | Format::Aac, _) if parts == Parts::Settings => f.fine(AAC),
        _ => {}
    }
}

/// The rows of the list `which`, as text. Empty when it is none of these.
pub fn rows(v: &OutputFormat, same: &str, which: &str) -> Vec<String> {
    let texts = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    let same = std::iter::once(same.to_string());
    match which {
        "format" => FORMATS.iter().map(|x| x.1.to_string()).collect(),
        "preset" => texts(&PRESETS.map(|p| p.0)),
        "rate" => same
            .chain(of::OUTPUT_RATES.iter().map(|r| rate_name(v.kind, *r)))
            .collect(),
        "channels" => same.chain(["Mono".into(), "Stereo".into()]).collect(),
        "depth" => {
            let own = of::depths_for(v.kind);
            same.chain(own.iter().map(|d| d.1.to_string())).collect()
        }
        "quality" => texts(&QUALITY.map(|q| q.1)),
        "dither" => texts(&DITHER.map(|q| q.1)),
        "amount" => texts(&AMOUNTS.map(|q| q.1)),
        "shaping" => texts(&SHAPING.map(|q| q.1)),
        "mode" => texts(&["Constant", "Variable"]),
        "kbps" => {
            let all = of::MP3_BITRATES.iter();
            all.map(|b| kbps_name(*b, "common")).collect()
        }
        "aac" => {
            let all = of::AAC_BITRATES.iter();
            all.map(|b| kbps_name(*b, "music")).collect()
        }
        "vorbis" => (0..11).map(vorbis_name).collect(),
        "opus" => of::OPUS_BITRATES.iter().map(|b| opus_name(*b)).collect(),
        "vbr" => (0..10).map(quality_name).collect(),
        "level" => (0..9).map(level_name).collect(),
        _ => Vec::new(),
    }
}

/// Row `n` of the list `what` was picked, for any list but the format's own. False when it is none
/// of these.
pub fn picked(v: &mut OutputFormat, what: &str, n: usize) -> bool {
    // The first row of these keeps what the source has.
    let past = n.checked_sub(1);
    match what {
        "preset" => {
            let Some((_, rate, channels, depth)) = PRESETS.get(n) else {
                return true;
            };
            v.sample_rate = Some(*rate);
            v.channels = Some(*channels);
            let has = of::depths_for(v.kind).iter().any(|d| d.0 == *depth);
            v.bit_depth = has.then_some(*depth);
            if n == 0 {
                v.dither = true;
                v.dither_kind = of::DitherKind::Triangular;
                v.noise_shaping = of::Shaping::Light;
            }
        }
        "rate" => v.sample_rate = past.and_then(|i| of::OUTPUT_RATES.get(i).copied()),
        "channels" => v.channels = past.map(|i| i as u8 + 1),
        "depth" => {
            let own = of::depths_for(v.kind);
            v.bit_depth = past.and_then(|i| own.get(i)).map(|d| d.0);
        }
        "quality" => v.resample_quality = QUALITY.get(n).map_or(v.resample_quality, |q| q.0),
        "dither" => match DITHER.get(n).and_then(|d| d.0) {
            Some(kind) => (v.dither, v.dither_kind) = (true, kind),
            None => v.dither = false,
        },
        "amount" => v.dither_amount = AMOUNTS.get(n).map_or(1.0, |a| a.0),
        "shaping" => v.noise_shaping = SHAPING.get(n).map_or(v.noise_shaping, |a| a.0),
        "mode" => v.mp3_vbr = n == 1,
        "kbps" => v.mp3_bitrate = of::MP3_BITRATES.get(n).copied().unwrap_or(192),
        "aac" => v.aac_bitrate = of::AAC_BITRATES.get(n).copied().unwrap_or(128),
        "vorbis" => v.vorbis_quality = n.min(10) as u32,
        "opus" => v.opus_bitrate = of::OPUS_BITRATES.get(n).copied().unwrap_or(96),
        "vbr" => v.mp3_quality = n.min(9) as u32,
        "level" => v.flac_level = n.min(8) as u32,
        _ => return false,
    }
    true
}

/// A rate as Sample Settings writes it.
fn rate_hz(kind: Format, r: u32) -> String {
    let over = kind == Format::Mp3 && f64::from(r) > of::MP3_MAX_RATE;
    let hz = crate::modal_start::rate_name(r);
    format!("{hz}{}", if over { " (MP3 uses 48 kHz)" } else { "" })
}

/// The rows of a list in Sample Settings.
pub fn sample_rows(v: &OutputFormat, same: &str, which: &str) -> Vec<String> {
    if which != "rate" {
        return rows(v, same, which);
    }
    let rates = of::OUTPUT_RATES.iter().map(|r| rate_hz(v.kind, *r));
    std::iter::once(same.to_string()).chain(rates).collect()
}

/// Which of Sample Settings' folded parts are open: the mono mix and the dither.
pub type Unfolded = [bool; 2];

/// Sample Settings, as Batch Convert and Convert Sample Type ask it: each part in a box of its own.
pub fn sample(v: &OutputFormat, same: &str, open: Unfolded, f: &mut Form) {
    const WIDE: f32 = 70.0;
    let all = cells(v, same, Parts::Type);
    let shown = |act: &str| {
        let cell = all.iter().find(|c| c.2 == act);
        cell.map_or(String::new(), |c| c.1.clone())
    };
    let pick = |f: &mut Form, name: &str, said: &str, on: bool, act: &str| {
        let b = f.at(0.0, WIDE, 24.0);
        f.text(b, name, FONT_SIZE, TEXT_DIM, Face::Plain);
        let x = WIDE + 8.0;
        let b = f.at(x, f.width() - x, 24.0);
        f.pick(b, said, on, act);
        f.y += 30.0;
    };
    let fold = |f: &mut Form, name: &str, on: bool, act: &str| {
        let b = f.at(0.0, f.width(), 20.0);
        let arrow = if on { "▾" } else { "▸" };
        f.text(
            b,
            &format!("{arrow} {name}"),
            FONT_SIZE,
            TEXT_DIM,
            Face::Plain,
        );
        f.press(b, act);
        f.y += 26.0;
    };
    f.boxed("Preset", |f| {
        pick(
            f,
            "Preset",
            "Pick a starting point\u{2026}",
            true,
            "list:preset",
        );
    });
    f.boxed("Sample rate", |f| {
        let rate = v.sample_rate.map_or(same.into(), |r| rate_hz(v.kind, r));
        pick(f, "Rate", &rate, true, "list:rate");
        let quality = QUALITY.iter().find(|q| q.0 == v.resample_quality);
        let quality = quality.map_or("", |q| q.1);
        pick(f, "Quality", quality, v.sample_rate.is_some(), "list:quality");
        f.fine("Rate changes are filtered so nothing folds back as noise. Higher quality filters longer: sharper at the top, slower to convert.");
        f.y -= 4.0;
    });
    f.boxed("Channels", |f| {
        pick(f, "Channels", &shown("list:channels"), true, "list:channels");
        fold(f, "Mono mix", open[0], "unfold:0");
        if !open[0] {
            return;
        }
        let mono = v.channels == Some(1);
        for (name, share, what) in [
            ("Left", v.mix_left, "slide:mixLeft"),
            ("Right", v.mix_right, "slide:mixRight"),
        ] {
            let ink = if mono { TEXT_DIM } else { TEXT_FAINT };
            let b = f.at(0.0, WIDE, 24.0);
            f.text(b, name, FONT_SIZE, ink, Face::Plain);
            let x = WIDE + 8.0;
            let b = f.at(x, f.width() - x - 50.0, 24.0);
            match mono {
                true => f.slide(b, share as f32, what),
                false => f.quiet_slide(b, share as f32),
            }
            let b = f.at(f.width() - 44.0, 44.0, 24.0);
            let said = format!("{}%", (share * 100.0).round());
            f.text_right(b, &said, FONT_SIZE, ink, Face::Plain);
            f.y += 30.0;
        }
        f.fine(match mono {
            true => "How much of each side goes into the mono file. 50% each keeps the level of centered speech.",
            false => "Used when the files become mono.",
        });
        f.y -= 4.0;
    });
    let depths = !of::depths_for(v.kind).is_empty();
    f.boxed("Bit depth", |f| {
        match depths {
            true => pick(f, "Depth", &shown("list:depth"), true, "list:depth"),
            false => pick(f, "Depth", "Set by the format", false, "list:depth"),
        }
        fold(f, "Dither", open[1], "unfold:1");
        if !open[1] {
            return;
        }
        let kind = v.dither.then_some(v.dither_kind);
        let name = DITHER.iter().find(|d| d.0 == kind).map_or("", |d| d.1);
        pick(f, "Dither", name, true, "list:dither");
        let name = AMOUNTS.iter().find(|a| a.0 == v.dither_amount);
        pick(f, "Amount", name.map_or("", |a| a.1), v.dither, "list:amount");
        let name = SHAPING.iter().find(|a| a.0 == v.noise_shaping);
        pick(f, "Shaping", name.map_or("", |a| a.1), true, "list:shaping");
        f.fine("Dither adds a whisper of noise when going to fewer bits so quiet fades stay smooth. Leave it on unless the file is going straight back into an editor. Noise shaping tucks the rounding noise up where the ear hears it least. 32-bit float never needs either.");
        f.y -= 4.0;
    });
}

/// A slider of the mono mix, put at `share`.
pub fn mixed(v: &mut OutputFormat, what: &str, share: f32) {
    let share = (f64::from(share) * 100.0).round() / 100.0;
    match what {
        "mixLeft" => v.mix_left = share,
        "mixRight" => v.mix_right = share,
        _ => {}
    }
}
