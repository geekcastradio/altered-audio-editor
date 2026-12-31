// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! DAWproject for a session: an open project format several audio programs read, a zip with
//! `project.xml` and the audio inside. Written from the published format description. Tracks keep
//! their name, color, level, pan, mute and solo; clips keep their place, fades and name; markers
//! and the tempo come along. The reader is `dawproject_import.rs`.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{BufWriter, Read, Seek, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use zip::write::SimpleFileOptions;

use super::interchange::{lane_name, lanes, InClip, InSession};
use crate::session::model::{Session, Track, TrackKind};

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            // Characters XML has no way to hold.
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// Files by path: where each lies in the zip.
type Inside = HashMap<String, String>;

fn places(input: &InSession) -> (Vec<(String, String)>, Inside) {
    let mut list = Vec::new();
    let mut inside = Inside::new();
    for c in &input.clips {
        if inside.contains_key(&c.path) {
            continue;
        }
        let file = c.path.replace('\\', "/");
        let name = file.rsplit('/').next().unwrap_or("audio.wav").to_string();
        let taken = |n: &str| inside.values().any(|v: &String| v.eq_ignore_ascii_case(n));
        let mut at = format!("audio/{name}");
        let mut n = 2;
        while taken(&at) {
            at = format!("audio/{n} {name}");
            n += 1;
        }
        inside.insert(c.path.clone(), at.clone());
        list.push((c.path.clone(), at));
    }
    (list, inside)
}

struct Ids(u32);

impl Ids {
    fn next(&mut self) -> String {
        self.0 += 1;
        format!("id{}", self.0)
    }
}

fn track_xml(t: &Track, name: &str, id: &str, ids: &mut Ids, to: &str) -> String {
    let (channel, mute, pan, volume) = (ids.next(), ids.next(), ids.next(), ids.next());
    let color = t
        .color
        .as_deref()
        .filter(|c| c.starts_with('#'))
        .map(|c| format!(" color=\"{}\"", esc(c)))
        .unwrap_or_default();
    let level = if t.volume_db <= -96.0 {
        0.0
    } else {
        10f64.powf(t.volume_db / 20.0)
    };
    format!(
        r#"<Track contentType="audio" loaded="true" id="{id}" name="{}"{color}><Channel audioChannels="2" destination="{to}" role="regular" solo="{}" id="{channel}"><Mute value="{}" id="{mute}" name="Mute"/><Pan max="1.0" min="0.0" unit="normalized" value="{}" id="{pan}" name="Pan"/><Volume max="16.0" min="0.0" unit="linear" value="{level}" id="{volume}" name="Volume"/></Channel></Track>
"#,
        esc(name),
        t.solo,
        t.muted,
        (t.pan.clamp(-100.0, 100.0) + 100.0) / 200.0,
    )
}

fn project_xml(session: &Session, input: &InSession, inside: &Inside) -> String {
    let rate = f64::from(session.sample_rate.max(1));
    let bpm = session.tempo.bpm;
    // Places in time are beats, which every reader takes; places in a file are seconds.
    let beats = |n: u64| n as f64 / rate * bpm / 60.0;
    let mut ids = Ids(0);
    let master = ids.next();
    let (mut tracks, mut clips) = (String::new(), String::new());
    let audio = session
        .tracks
        .iter()
        .filter(|t| matches!(t.kind, TrackKind::Audio));
    for (n, t) in audio.enumerate() {
        let mut all = lanes(&input.clips, n);
        if all.is_empty() {
            all.push(Vec::new());
        }
        for (l, lane) in all.into_iter().enumerate() {
            let id = ids.next();
            tracks += &track_xml(t, &lane_name(&t.name, l), &id, &mut ids, &master);
            let _ = writeln!(
                clips,
                r#"<Lanes track="{id}" id="{}"><Clips id="{}">"#,
                ids.next(),
                ids.next()
            );
            for c in lane {
                clips += &clip_xml(c, inside, rate, beats, &mut ids);
            }
            clips += "</Clips></Lanes>\n";
        }
    }
    let mut markers = String::new();
    for m in &input.markers {
        let _ = writeln!(
            markers,
            r#"<Marker time="{}" name="{}"/>"#,
            beats(m.start),
            esc(&m.name)
        );
    }
    if !markers.is_empty() {
        markers = format!("<Markers id=\"{}\">\n{markers}</Markers>\n", ids.next());
    }
    let meter = &session.tempo;
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n");
    let _ = write!(
        x,
        r#"<Project version="1.0">
<Application name="Altered Audio Editor" version="{}"/>
<Transport><Tempo max="666.0" min="20.0" unit="bpm" value="{bpm}" id="{}" name="Tempo"/><TimeSignature denominator="{}" numerator="{}" id="{}"/></Transport>
<Structure>
{tracks}<Track contentType="audio" loaded="true" id="{}" name="Master"><Channel audioChannels="2" role="master" solo="false" id="{master}"><Mute value="false" id="{}" name="Mute"/><Pan max="1.0" min="0.0" unit="normalized" value="0.5" id="{}" name="Pan"/><Volume max="16.0" min="0.0" unit="linear" value="{}" id="{}" name="Volume"/></Channel></Track>
</Structure>
<Arrangement id="{}">
<Lanes timeUnit="beats" id="{}">
{clips}</Lanes>
{markers}</Arrangement>
<Scenes/>
</Project>
"#,
        super::interchange::PROGRAM_VERSION,
        ids.next(),
        meter.beat_unit,
        meter.beats_per_bar,
        ids.next(),
        ids.next(),
        ids.next(),
        ids.next(),
        10f64.powf(session.master.volume_db.max(-96.0) / 20.0),
        ids.next(),
        ids.next(),
        ids.next(),
    );
    x
}

fn clip_xml(
    c: &InClip,
    inside: &Inside,
    rate: f64,
    beats: impl Fn(u64) -> f64,
    ids: &mut Ids,
) -> String {
    let media = c.media_length.unwrap_or(c.source_start + c.length) as f64 / rate;
    format!(
        r#"<Clip time="{}" duration="{}" contentTimeUnit="seconds" playStart="{}" fadeTimeUnit="beats" fadeInTime="{}" fadeOutTime="{}" name="{}"><Audio channels="{}" duration="{media}" sampleRate="{}" id="{}"><File path="{}"/></Audio></Clip>
"#,
        beats(c.start),
        beats(c.length),
        c.source_start as f64 / rate,
        beats(c.fades.0.min(c.length)),
        beats(c.fades.1.min(c.length)),
        esc(&c.name),
        c.channels.max(1),
        c.media_rate,
        ids.next(),
        esc(inside.get(&c.path).map_or("", String::as_str)),
    )
}

/// Writes the project file, audio and all. Written beside its place and moved there when done, so
/// a stopped export leaves nothing.
pub fn write(
    session: &Session,
    input: &InSession,
    path: &Path,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let mut part = path.as_os_str().to_os_string();
    part.push(".part");
    let part = std::path::PathBuf::from(part);
    let done = pack(session, input, &part, cancel)
        .and_then(|()| std::fs::rename(&part, path).map_err(|e| e.to_string()));
    if done.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    done
}

fn pack(
    session: &Session,
    input: &InSession,
    to: &Path,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let said = |e: &dyn std::fmt::Display| format!("The project file could not be written: {e}");
    let (files, inside) = places(input);
    let file = File::create(to).map_err(|e| said(&e))?;
    let mut zip = zip::ZipWriter::new(BufWriter::new(file));
    let text = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let xml = project_xml(session, input, &inside);
    let about = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<MetaData><Title>{}</Title></MetaData>\n",
        esc(&input.title)
    );
    for (name, body) in [("project.xml", xml), ("metadata.xml", about)] {
        zip.start_file(name, text).map_err(|e| said(&e))?;
        zip.write_all(body.as_bytes()).map_err(|e| said(&e))?;
    }
    for (from, name) in &files {
        let mut src = File::open(from).map_err(|e| format!("Could not read {from}: {e}"))?;
        let long = src.seek(std::io::SeekFrom::End(0)).map_err(|e| said(&e))?;
        src.rewind().map_err(|e| said(&e))?;
        let raw = SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored)
            .large_file(long >= u64::from(u32::MAX));
        zip.start_file(name.as_str(), raw).map_err(|e| said(&e))?;
        let mut block = vec![0u8; 1 << 20];
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err("Stopped.".into());
            }
            let n = src.read(&mut block).map_err(|e| said(&e))?;
            if n == 0 {
                break;
            }
            zip.write_all(&block[..n]).map_err(|e| said(&e))?;
        }
    }
    let mut out = zip.finish().map_err(|e| said(&e))?;
    out.flush().map_err(|e| said(&e))
}
