// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Builds a session from a `.dawproject` file (an open exchange format: a zip holding
//! `project.xml` and the audio). Written from the published format description. Audio tracks
//! come across with their name, level, pan, mute and solo. Audio clips keep their place, length,
//! where in the file they start, fades and name; markers come across too. Audio kept inside the
//! zip is unpacked into a folder next to the project file (`<name> media`) so the session can
//! use it. Plug-ins, automation, tempo changes, tempo warping and note tracks are not brought
//! in, and the report names what was left out. A clip whose file cannot be found is still
//! placed, so the edit survives.

use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

use roxmltree::{Document, Node};

use crate::otio_import::{note, samples, OtioError, OtioImported, OtioReport};
use crate::rpp_import::media_for;
use crate::session::model::{
    new_id, ChannelLayout, Clip, Fade, Id, Marker, MarkerKind, Session, Track,
};

/// The most a single unpacked audio file may be, so a crafted file cannot fill the disk.
const MAX_AUDIO_BYTES: u64 = 4 << 30;
/// The most the project description may be.
const MAX_XML_BYTES: u64 = 256 << 20;

/// Turns the file's time units into seconds at one tempo.
struct Clock {
    bpm: f64,
}

impl Clock {
    fn seconds(&self, value: f64, unit: &str) -> f64 {
        if unit == "seconds" {
            value
        } else {
            value * 60.0 / self.bpm
        }
    }
}

fn num(n: Node, name: &str) -> Option<f64> {
    n.attribute(name)?.trim().parse().ok()
}

/// A parameter element such as `<Volume value=".." unit=".."/>` below `parent`.
fn param<'a>(parent: Node<'a, 'a>, tag: &str) -> Option<Node<'a, 'a>> {
    parent
        .children()
        .find(|c| c.has_tag_name(tag) && c.attribute("value").is_some())
}

struct TrackInfo {
    name: String,
    volume_db: f64,
    pan: f64,
    muted: bool,
    solo: bool,
}

fn track_info(t: Node) -> TrackInfo {
    let mut info = TrackInfo {
        name: t.attribute("name").unwrap_or("").to_string(),
        volume_db: 0.0,
        pan: 0.0,
        muted: false,
        solo: false,
    };
    let Some(ch) = t.children().find(|c| c.has_tag_name("Channel")) else {
        return info;
    };
    if let Some(v) = param(ch, "Volume") {
        if let Some(x) = num(v, "value") {
            info.volume_db = if v.attribute("unit") == Some("decibel") {
                x
            } else if x > 0.0 {
                20.0 * x.log10()
            } else {
                -96.0
            };
            info.volume_db = info.volume_db.clamp(-96.0, 24.0);
        }
    }
    if let Some(p) = param(ch, "Pan") {
        if let Some(x) = num(p, "value") {
            let (lo, hi) = (num(p, "min").unwrap_or(0.0), num(p, "max").unwrap_or(1.0));
            if hi > lo {
                info.pan = (((x - lo) / (hi - lo)) * 200.0 - 100.0).clamp(-100.0, 100.0);
            }
        }
    }
    info.muted = param(ch, "Mute").and_then(|m| m.attribute("value")) == Some("true");
    info.solo = ch.attribute("solo") == Some("true");
    info
}

/// One audio clip, in seconds.
struct Item {
    name: String,
    file: String,
    at: f64,
    source_start: f64,
    length: f64,
    fade_in: f64,
    fade_out: f64,
}

/// Where the audio of a clip is: `external` files are named by path, the others live in the zip.
pub(crate) struct AudioRef {
    pub(crate) path: String,
    pub(crate) external: bool,
}

fn audio_of<'a>(clip: Node<'a, 'a>) -> Option<(Node<'a, 'a>, AudioRef)> {
    let audio = clip.descendants().find(|n| n.has_tag_name("Audio"))?;
    let file = audio.children().find(|n| n.has_tag_name("File"))?;
    Some((
        audio,
        AudioRef {
            path: file.attribute("path")?.to_string(),
            external: file.attribute("external") == Some("true"),
        },
    ))
}

/// Builds the session. `resolve` turns an audio reference into a path on disk (unpacking it
/// first when it lives inside the zip) or says why it cannot.
pub(crate) fn build(
    xml: &str,
    name: &str,
    base: &Path,
    resolve: &mut dyn FnMut(&AudioRef) -> Result<String, String>,
) -> Result<OtioImported, OtioError> {
    let doc = Document::parse(xml.trim_start_matches('\u{feff}'))
        .map_err(|e| OtioError::Parse(format!("This is not a readable project file ({e}).")))?;
    let root = doc.root_element();
    if !root.has_tag_name("Project") {
        return Err(OtioError::Parse(
            "This is not a project file in the DAWproject format.".into(),
        ));
    }
    let mut report = OtioReport::default();
    let transport = root.children().find(|n| n.has_tag_name("Transport"));
    let tempo_node = transport.and_then(|t| t.children().find(|n| n.has_tag_name("Tempo")));
    let bpm = tempo_node
        .and_then(|t| num(t, "value"))
        .filter(|b| *b > 0.0 && b.is_finite())
        .unwrap_or(120.0);
    if tempo_node.is_some_and(|t| t.children().any(|c| c.is_element())) {
        note(&mut report.left_out, "tempo changes");
    }
    let clock = Clock { bpm };

    let mut tracks: HashMap<&str, TrackInfo> = HashMap::new();
    for t in root.descendants().filter(|n| n.has_tag_name("Track")) {
        let Some(id) = t.attribute("id") else {
            continue;
        };
        if t.attribute("contentType")
            .unwrap_or("audio")
            .contains("audio")
        {
            tracks.insert(id, track_info(t));
        } else {
            note(&mut report.left_out, "note tracks");
        }
        if t.descendants()
            .any(|n| n.has_tag_name("Devices") || n.has_tag_name("Plugin"))
        {
            note(&mut report.left_out, "plug-ins and effects");
        }
    }

    let mut rate: u32 = 0;
    let mut markers: Vec<(f64, String, String)> = Vec::new();
    // Clips per track id, in file order.
    let mut by_track: Vec<(&str, Vec<Item>)> = Vec::new();
    let mut files: HashMap<String, String> = HashMap::new();
    let mut unreadable: Vec<String> = Vec::new();

    if let Some(arr) = root.children().find(|n| n.has_tag_name("Arrangement")) {
        let unit_of = |n: Node| n.attribute("timeUnit").unwrap_or("beats").to_string();
        for top in arr.children().filter(|n| n.has_tag_name("Lanes")) {
            let lane_unit = unit_of(top);
            for lane in top.descendants().filter(|n| n.has_tag_name("Lanes")) {
                let Some(track_id) = lane.attribute("track") else {
                    continue;
                };
                let Some((&tid, _)) = tracks.get_key_value(track_id) else {
                    continue;
                };
                let mut items = Vec::new();
                for clips in lane.children().filter(|n| n.has_tag_name("Clips")) {
                    let unit = if clips.attribute("timeUnit").is_some() {
                        unit_of(clips)
                    } else {
                        lane_unit.clone()
                    };
                    for clip in clips.children().filter(|n| n.has_tag_name("Clip")) {
                        let Some((audio, aref)) = audio_of(clip) else {
                            note(&mut report.left_out, "clips that are not audio");
                            continue;
                        };
                        if clip.descendants().any(|n| n.has_tag_name("Warps")) {
                            note(
                                &mut report.left_out,
                                "tempo warping (clips play at their own speed)",
                            );
                        }
                        let content_unit = clip.attribute("contentTimeUnit").unwrap_or(&unit);
                        let at = clock.seconds(num(clip, "time").unwrap_or(0.0), &unit);
                        let length = clock.seconds(num(clip, "duration").unwrap_or(0.0), &unit);
                        let source_start =
                            clock.seconds(num(clip, "playStart").unwrap_or(0.0), content_unit);
                        if let Some(r) = num(audio, "sampleRate") {
                            if rate == 0 && (8_000.0..=384_000.0).contains(&r) {
                                rate = r as u32;
                            }
                        }
                        let key = format!("{}|{}", aref.external, aref.path);
                        if !files.contains_key(&key) && !unreadable.contains(&key) {
                            match resolve(&aref) {
                                Ok(p) => {
                                    files.insert(key.clone(), p);
                                }
                                Err(e) => {
                                    note(&mut report.left_out, &e);
                                    unreadable.push(key.clone());
                                }
                            }
                        }
                        let Some(file) = files.get(&key) else {
                            continue;
                        };
                        items.push(Item {
                            name: clip.attribute("name").unwrap_or("").to_string(),
                            file: file.clone(),
                            at,
                            source_start,
                            length,
                            fade_in: clock.seconds(num(clip, "fadeInTime").unwrap_or(0.0), &unit),
                            fade_out: clock.seconds(num(clip, "fadeOutTime").unwrap_or(0.0), &unit),
                        });
                    }
                }
                if !items.is_empty() {
                    by_track.push((tid, items));
                }
            }
            if top.descendants().any(|n| n.has_tag_name("Points")) {
                note(&mut report.left_out, "automation");
            }
        }
        let marker_unit = unit_of(arr);
        for m in arr
            .descendants()
            .filter(|n| n.has_tag_name("Marker") && n.attribute("time").is_some())
        {
            markers.push((
                clock.seconds(num(m, "time").unwrap_or(0.0), &marker_unit),
                m.attribute("name").unwrap_or("").to_string(),
                m.attribute("comment").unwrap_or("").to_string(),
            ));
        }
    }
    let rate = if rate == 0 { 48_000 } else { rate };

    let mut session = Session::new(name, rate);
    let mut missing: Vec<Id> = Vec::new();
    let mut media_ids: HashMap<String, Id> = HashMap::new();
    for (tid, items) in by_track {
        let info = &tracks[tid];
        let mut clips: Vec<Clip> = Vec::new();
        for it in items {
            if it.length <= 0.0 {
                continue;
            }
            let media_id = match media_ids.get(&it.file) {
                Some(id) => *id,
                None => {
                    let need = samples(it.source_start + it.length, rate);
                    let (m, found) = media_for(&it.file, base, rate, 2, need);
                    if !found {
                        missing.push(m.id);
                        report.missing_files.push(m.path.clone());
                    }
                    let id = m.id;
                    session.media.push(m);
                    media_ids.insert(it.file.clone(), id);
                    id
                }
            };
            let (m_rate, m_len) = session
                .media
                .iter()
                .find(|m| m.id == media_id)
                .map_or((rate, u64::MAX), |m| (m.sample_rate, m.length));
            let source_in = samples(it.source_start, m_rate);
            let mut source_out = source_in + samples(it.length, m_rate).max(1);
            if missing.contains(&media_id) {
                if let Some(m) = session.media.iter_mut().find(|m| m.id == media_id) {
                    m.length = m.length.max(source_out);
                }
            } else if m_len != u64::MAX {
                source_out = source_out.min(m_len);
            }
            if source_out <= source_in {
                continue;
            }
            clips.push(Clip {
                extra: Default::default(),
                id: new_id(),
                name: if it.name.is_empty() {
                    "Clip".into()
                } else {
                    it.name
                },
                media_id,
                start: samples(it.at.max(0.0), rate),
                source_in,
                source_out,
                gain_db: 0.0,
                muted: false,
                locked: false,
                color: None,
                fade_in: Fade {
                    length: samples(it.fade_in, rate),
                    ..Fade::default()
                },
                fade_out: Fade {
                    length: samples(it.fade_out, rate),
                    ..Fade::default()
                },
                envelopes: Vec::new(),
                effects: Default::default(),
                group: None,
                looped: None,
                stretch: None,
                audio_type: None,
                channel_mix: None,
                reversed: false,
                inverted: false,
                take: None,
                spectral_mask: None,
            });
        }
        if clips.is_empty() {
            continue;
        }
        clips.sort_by_key(|c| c.start);
        let label = if info.name.is_empty() {
            "Track".to_string()
        } else {
            info.name.clone()
        };
        // Tracks that share an id-less lane list can repeat; one session track per lane.
        let mut track = Track::new(label, ChannelLayout::Stereo);
        track.volume_db = info.volume_db;
        track.pan = info.pan;
        track.muted = info.muted;
        track.solo = info.solo;
        report.clips += clips.len();
        track.clips = clips;
        session.tracks.push(track);
        report.tracks += 1;
    }
    if report.tracks == 0 {
        return Err(OtioError::Parse(
            "This project has no audio clips to bring in.".into(),
        ));
    }
    let mut out: Vec<Marker> = markers
        .iter()
        .filter(|m| m.0 >= 0.0)
        .map(|(t, n, c)| Marker {
            id: new_id(),
            name: n.clone(),
            kind: MarkerKind::Cue,
            position: samples(*t, rate),
            duration: 0,
            description: c.clone(),
            chapter: None,
            contracted_duration: None,
            color: None,
            clip_id: None,
        })
        .collect();
    out.sort_by_key(|m| m.position);
    report.markers = out.len();
    session.markers = out;
    Ok(OtioImported {
        session,
        report,
        missing,
    })
}

/// A path inside the zip that is a plain relative one: no drive, no root, no `..`.
fn plain_relative(p: &str) -> Option<PathBuf> {
    let path = Path::new(p);
    if p.is_empty() || path.is_absolute() || p.contains('\\') {
        return None;
    }
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::Normal(s) => out.push(s),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// Reads a `.dawproject` file and builds a session.
pub fn import(path: &Path) -> Result<OtioImported, OtioError> {
    let file = fs::File::open(path)?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| {
        OtioError::Parse("This is not a project file in the DAWproject format.".into())
    })?;
    let mut xml = String::new();
    {
        let entry = zip.by_name("project.xml").map_err(|_| {
            OtioError::Parse("This file has no project.xml, so it is not a DAWproject file.".into())
        })?;
        let mut limited = entry.take(MAX_XML_BYTES);
        let mut bytes = Vec::new();
        limited.read_to_end(&mut bytes)?;
        xml.push_str(&String::from_utf8_lossy(&bytes));
    }
    let name = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Imported Project".into());
    let base = path.parent().unwrap_or(Path::new(""));
    let media_dir = base.join(format!("{name} media"));
    let mut resolve = |a: &AudioRef| -> Result<String, String> {
        if a.external {
            return Ok(a.path.clone());
        }
        let rel = plain_relative(&a.path)
            .ok_or_else(|| format!("an audio file with an unsafe name ({})", a.path))?;
        let dest = media_dir.join(&rel);
        let mut entry = zip
            .by_name(&a.path)
            .map_err(|_| format!("audio missing from the project file ({})", a.path))?;
        if let Some(dir) = dest.parent() {
            fs::create_dir_all(dir)
                .map_err(|e| format!("the audio folder could not be made ({e})"))?;
        }
        // Never overwrite a file that is already there.
        if !dest.exists() {
            let tmp = dest.with_extension("part");
            let mut out = fs::File::create(&tmp)
                .map_err(|e| format!("an audio file could not be written ({e})"))?;
            let mut limited = (&mut entry).take(MAX_AUDIO_BYTES);
            std::io::copy(&mut limited, &mut out)
                .and_then(|_| out.flush())
                .map_err(|e| format!("an audio file could not be unpacked ({e})"))?;
            fs::rename(&tmp, &dest)
                .map_err(|e| format!("an audio file could not be saved ({e})"))?;
        }
        Ok(dest.to_string_lossy().into_owned())
    };
    build(&xml, &name, base, &mut resolve)
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<Project version="1.0">
  <Application name="Test" version="1"/>
  <Transport><Tempo unit="bpm" value="120.0" id="t"/><TimeSignature numerator="4" denominator="4" id="s"/></Transport>
  <Structure>
    <Track contentType="audio" id="a" name="Host">
      <Channel audioChannels="2" role="regular" solo="true" id="ca">
        <Volume max="2" min="0" unit="linear" value="0.5" id="v"/>
        <Pan max="1" min="0" unit="normalized" value="0.75" id="p"/>
        <Mute value="false" id="m"/>
      </Channel>
    </Track>
    <Track contentType="audio" id="b" name="Guest">
      <Channel audioChannels="1" role="regular" id="cb"><Mute value="true" id="m2"/></Channel>
    </Track>
    <Track contentType="notes" id="n" name="Keys"><Channel id="cn"/></Track>
  </Structure>
  <Arrangement id="arr">
    <Lanes timeUnit="beats" id="l0">
      <Lanes track="a" id="l1"><Clips id="c1">
        <Clip time="0.0" duration="4.0" contentTimeUnit="seconds" playStart="1.0" name="Intro" fadeInTime="0.5" fadeOutTime="1.0">
          <Audio channels="2" duration="30.0" sampleRate="44100" id="au1"><File path="audio/host.wav" external="false"/></Audio>
        </Clip>
        <Clip time="8.0" duration="2.0" name="Take">
          <Audio channels="2" duration="30.0" sampleRate="44100" id="au2"><File path="audio/host.wav" external="false"/></Audio>
        </Clip>
      </Clips></Lanes>
      <Lanes track="b" id="l2"><Clips id="c2">
        <Clip time="2.0" duration="2.0" contentTimeUnit="seconds">
          <Audio channels="1" sampleRate="44100" id="au3"><File path="/nowhere/guest.wav" external="true"/></Audio>
        </Clip>
      </Clips></Lanes>
      <Lanes track="n" id="l3"><Clips id="c3"><Clip time="0" duration="4"><Notes id="x"/></Clip></Clips></Lanes>
    </Lanes>
    <Markers id="mk"><Marker time="4.0" name="Ad break" comment="30 seconds"/></Markers>
  </Arrangement>
</Project>"##;

    fn plain(a: &AudioRef) -> Result<String, String> {
        Ok(a.path.clone())
    }

    #[test]
    fn tracks_clips_and_markers_come_across() {
        let r = build(XML, "Ep", Path::new(""), &mut plain).expect("imports");
        assert_eq!(r.report.tracks, 2);
        assert_eq!(r.report.clips, 3);
        assert_eq!(r.report.markers, 1);
        assert_eq!(r.session.sample_rate, 44_100);
        let host = &r.session.tracks[0];
        assert_eq!(host.name, "Host");
        assert!((host.volume_db + 6.02).abs() < 0.05, "{}", host.volume_db);
        assert!((host.pan - 50.0).abs() < 1e-9);
        assert!(host.solo && !host.muted);
        // 120 bpm: a beat is half a second. The first clip starts at 0, lasts 2 s, starts 1 s in.
        let c = &host.clips[0];
        assert_eq!(c.start, 0);
        assert_eq!(c.source_in, 44_100);
        assert_eq!(c.source_out - c.source_in, 88_200);
        assert_eq!(c.fade_in.length, 11_025);
        // Beat 8 is 4 seconds.
        assert_eq!(host.clips[1].start, 4 * 44_100);
        assert_eq!(host.clips[1].source_in, 0);
        let guest = &r.session.tracks[1];
        assert!(guest.muted);
        assert_eq!(guest.clips[0].start, 44_100);
        assert_eq!(r.session.markers[0].position, 2 * 44_100);
        assert_eq!(r.session.markers[0].description, "30 seconds");
        assert!(r.report.left_out.iter().any(|l| l.contains("note")));
        // The two files are not on this computer; their clips are placed anyway.
        assert_eq!(r.report.missing_files.len(), 2);
    }

    #[test]
    fn other_files_are_refused_with_a_plain_message() {
        let e = build("<xmeml/>", "x", Path::new(""), &mut plain).expect_err("refused");
        assert!(e.to_string().contains("DAWproject"));
        assert!(build("not xml", "x", Path::new(""), &mut plain).is_err());
        let none = r#"<Project><Structure/><Arrangement/></Project>"#;
        assert!(build(none, "x", Path::new(""), &mut plain).is_err());
    }

    #[test]
    fn an_audio_file_that_cannot_be_read_is_named_not_fatal() {
        let mut fail = |a: &AudioRef| -> Result<String, String> {
            if a.external {
                Ok(a.path.clone())
            } else {
                Err(format!("audio missing from the project file ({})", a.path))
            }
        };
        let r = build(XML, "Ep", Path::new(""), &mut fail).expect("imports the rest");
        assert_eq!(r.report.tracks, 1);
        assert!(r
            .report
            .left_out
            .iter()
            .any(|l| l.contains("audio/host.wav")));
    }

    #[test]
    fn zip_paths_must_be_plain_and_relative() {
        assert!(plain_relative("audio/a.wav").is_some());
        assert!(plain_relative("./audio/a.wav").is_some());
        assert!(plain_relative("../a.wav").is_none());
        assert!(plain_relative("audio/../../a.wav").is_none());
        assert!(plain_relative("/etc/passwd").is_none());
        assert!(plain_relative("C:\\x.wav").is_none());
        assert!(plain_relative("").is_none());
    }

    #[test]
    fn a_real_zip_unpacks_its_audio_next_to_the_project() {
        let dir = tempfile::tempdir().unwrap();
        let wav = {
            let mut c = std::io::Cursor::new(Vec::new());
            let spec = hound::WavSpec {
                channels: 1,
                sample_rate: 44_100,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            };
            let mut w = hound::WavWriter::new(&mut c, spec).unwrap();
            for i in 0..44_100 * 3 {
                w.write_sample(((i % 100) as i16 - 50) * 100).unwrap();
            }
            w.finalize().unwrap();
            c.into_inner()
        };
        let proj = dir.path().join("show.dawproject");
        {
            let mut z = zip::ZipWriter::new(fs::File::create(&proj).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("project.xml", o).unwrap();
            z.write_all(
                XML.replace("/nowhere/guest.wav", "audio/host.wav")
                    .replace("external=\"true\"", "external=\"false\"")
                    .as_bytes(),
            )
            .unwrap();
            z.start_file("audio/host.wav", o).unwrap();
            z.write_all(&wav).unwrap();
            z.finish().unwrap();
        }
        let r = import(&proj).expect("imports");
        assert_eq!(r.report.tracks, 2);
        assert!(
            r.report.missing_files.is_empty(),
            "{:?}",
            r.report.missing_files
        );
        let unpacked = dir.path().join("show media").join("audio").join("host.wav");
        assert!(unpacked.is_file());
        assert_eq!(r.session.media.len(), 1);
        assert_eq!(r.session.media[0].path, unpacked);
    }

    #[test]
    fn a_zip_without_a_project_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.dawproject");
        {
            let mut z = zip::ZipWriter::new(fs::File::create(&p).unwrap());
            z.start_file("other.txt", zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(b"hi").unwrap();
            z.finish().unwrap();
        }
        assert!(import(&p).unwrap_err().to_string().contains("project.xml"));
        fs::write(&p, b"plain text").unwrap();
        assert!(import(&p).is_err());
    }
}
