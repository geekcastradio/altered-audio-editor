// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Pre-render Track: a track's clips and Voice Chain, written to a file ahead of time so playback
//! reads that instead of running the effects.
//!
//! It never changes what is heard or what is saved. The session keeps every clip and effect, and
//! the track only carries a switch. A file is used only while it was made from exactly what the
//! track holds now: any edit to its clips or effects brings the effects back at once, and a new
//! file is made in the background once the editing pauses. The fader, pan, mute, sends and
//! volume and pan automation stay live, since they come after the chain. Exports always run the
//! effects themselves.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use crate::export::encode::OutputFormat;
use crate::export::mixdown::{mixdown, session_end, MixdownRequest};
use crate::session::model::{
    ChannelLayout, EffectChain, EnvelopeTarget, Id, MasterTrack, MediaRef, MixRole, Output, PanLaw,
    Session, Track, TrackKind,
};

/// The folder in the cache the files are kept in.
pub const FOLDER: &str = "pre-render";
/// Changes whenever a file made before would no longer match what the effects do.
const VERSION: u32 = 1;
/// How long the editing has to pause before a file is made.
const SETTLE: Duration = Duration::from_millis(1_500);
/// How long a reverb or an echo may ring on after the last clip.
const TAIL_SECS: u64 = 10;
/// A file nobody has played or made for this long goes.
const KEEP_DAYS: u64 = 14;

/// True while something plays or records: no file is made then, so the making never takes
/// processor time from what is heard.
static HOLD: AtomicU8 = AtomicU8::new(0);
pub const PLAYING: u8 = 1;
pub const RECORDING: u8 = 2;

pub fn hold(why: u8, on: bool) {
    if on {
        HOLD.fetch_or(why, Ordering::Relaxed);
    } else {
        HOLD.fetch_and(!why, Ordering::Relaxed);
    }
}

fn held() -> bool {
    HOLD.load(Ordering::Relaxed) != 0
}

/// What a track's switch is doing.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// The effects run live: the switch is on, and its file is not made yet.
    Waiting,
    /// Being made, in percent.
    Working(u8),
    /// Playing from the file, which is this many bytes.
    Ready(u64),
    /// The effects run live, and this is why.
    Live(String),
}

/// What the switch says about itself, for its tooltip.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Said {
    /// The file is made, and playback uses it.
    pub ready: bool,
    pub words: String,
}

/// The tooltip while the switch is off.
pub const OFF: &str = "Pre-render Track: play this track's clips and effects from a file, to take \
load off the processor. Your clips and effects stay as they are, and exports always use them.";
/// For what cannot be pre-rendered.
pub const ONLY_TRACKS: &str = "Only a track can be pre-rendered";

impl State {
    pub fn said(&self) -> Said {
        let words = match self {
            State::Waiting => {
                "Pre-render is on. The file is made while nothing plays or records; until then the effects run live.".into()
            }
            State::Working(n) => format!("Pre-rendering this track: {n}%. Until it is done the effects run live."),
            State::Ready(bytes) => {
                let mb = *bytes as f64 / 1_048_576.0;
                format!("Pre-rendered ({mb:.0} MB in the cache): this track plays from its file. An edit brings the effects back until a new file is made. Click to turn off.")
            }
            State::Live(why) => format!("Pre-render is on, but this track plays live. {why}"),
        };
        Said {
            ready: matches!(self, State::Ready(_)),
            words,
        }
    }
}

#[derive(Default)]
struct Shelf {
    folder: Option<PathBuf>,
    /// The session as it was last seen, the files it wants, and since when it wants those.
    seen: Option<(Instant, Session, Vec<u64>)>,
    /// A helper is at work.
    busy: bool,
    /// The file being made: from what, how far, and the way to stop it.
    now: Option<(u64, u8, Arc<AtomicBool>)>,
    /// What could not be made, and why. Tried again once the track changes.
    failed: HashMap<u64, String>,
    /// The files made since the program started.
    made: HashSet<PathBuf>,
}

fn shelf() -> MutexGuard<'static, Shelf> {
    static S: OnceLock<Mutex<Shelf>> = OnceLock::new();
    let all = S.get_or_init(Default::default).lock();
    all.unwrap_or_else(|e| e.into_inner())
}

/// Where the files go: a folder of its own in the cache. Clears out old ones the first time.
pub fn set_cache(root: &Path) {
    let folder = root.join(FOLDER);
    let mut all = shelf();
    if all.folder.as_ref() == Some(&folder) {
        return;
    }
    all.folder = Some(folder.clone());
    drop(all);
    std::thread::spawn(move || drop_old(&folder));
}

fn works(c: &EffectChain) -> bool {
    c.enabled && c.slots.iter().any(|s| s.enabled)
}

/// Why a track cannot be pre-rendered, if it cannot.
fn why_not(t: &Track) -> Option<&'static str> {
    if t.clips.is_empty() && t.midi_clips.is_empty() {
        return Some("The track has no clips.");
    }
    let keyed = t.effects.slots.iter();
    if t.effects.enabled && keyed.filter(|s| s.enabled).any(|s| s.sidechain.is_some()) {
        return Some("One of its effects listens to another track, so the effects run live.");
    }
    if t.effects.after_fader {
        return Some(
            "Its effects come after the fader, so they run live and follow every move of it.",
        );
    }
    let clips = t.clips.iter().any(|c| works(&c.effects));
    let lanes = crate::engine::automation::moves_chain(&t.envelopes);
    if !works(&t.effects) && !clips && !lanes && t.instrument.is_none() {
        return Some("No effect is on, so there is nothing to render.");
    }
    None
}

/// The track alone, as its file is made from: everything up to the end of its chain.
fn alone(s: &Session, t: &Track) -> Session {
    let mut one = t.clone();
    (one.volume_db, one.pan) = (0.0, 0.0);
    (one.muted, one.solo, one.mono, one.polarity_inverted) = (false, false, false, false);
    (one.space, one.output, one.mix_role) = (None, Output::Master, MixRole::default());
    one.sends.clear();
    one.envelopes
        .retain(|e| matches!(e.target, EnvelopeTarget::EffectParam { .. }));
    let used = |m: &MediaRef| t.clips.iter().any(|c| c.media_id == m.id);
    let mut out = Session::new("", s.sample_rate);
    out.media = s.media.iter().filter(|m| used(m)).cloned().collect();
    out.tempo = s.tempo.clone();
    out.pan_law = PanLaw::Balance;
    out.master = MasterTrack::default();
    out.master.channels = ChannelLayout::Stereo;
    out.tracks = vec![one];
    out
}

/// A number that stands for everything the file is made from. Ids count only by which is which,
/// so the same track read again from its file gives the same number.
fn key(only: &Session) -> u64 {
    let mut h = DefaultHasher::new();
    (VERSION, only.sample_rate).hash(&mut h);
    let t = &only.tracks[0];
    let mut clips = t.clips.clone();
    for c in clips.iter_mut() {
        c.name.clear();
        (c.locked, c.color, c.group) = (false, None, None);
    }
    let files: Vec<_> = clips
        .iter()
        .map(|c| {
            let m = only.media.iter().find(|m| m.id == c.media_id);
            // A file that was saved over is another file.
            let about = m.and_then(|m| std::fs::metadata(&m.path).ok());
            let about = about.map(|a| (a.len(), a.modified().ok()));
            (m.map(|m| (m.path.clone(), m.stream)), about)
        })
        .collect();
    files.hash(&mut h);
    let look = serde_json::json!({
        "clips": clips, "effects": t.effects, "envelopes": t.envelopes,
        "instrument": t.instrument, "midi": t.midi_clips, "channels": t.channels,
        "tempo": (!t.midi_clips.is_empty() || !t.effects.slots.is_empty()).then_some(&only.tempo),
    });
    without_ids(&look.to_string()).hash(&mut h);
    h.finish()
}

/// The text with every id replaced by its place in the order they first come up.
fn without_ids(text: &str) -> String {
    let mut seen: Vec<&str> = Vec::new();
    let parts = text.split('"').map(|p| {
        if p.len() != 36 || Id::parse_str(p).is_err() {
            return p.to_string();
        }
        let n = seen.iter().position(|q| *q == p).unwrap_or_else(|| {
            seen.push(p);
            seen.len() - 1
        });
        format!("#{n}")
    });
    parts.collect::<Vec<_>>().join("\"")
}

fn file_of(folder: &Path, key: u64) -> PathBuf {
    folder.join(format!("{key:016x}.wav"))
}

/// The tracks that want a file, each alone, and the number of its file.
fn wanted(s: &Session) -> Vec<(Session, u64)> {
    let on = |t: &&Track| t.pre_render && why_not(t).is_none();
    let all = s.tracks.iter().filter(on).map(|t| alone(s, t));
    all.map(|only| {
        let k = key(&only);
        (only, k)
    })
    .collect()
}

/// The session with its pre-rendered tracks playing their files, and which tracks those are.
/// `within`, when given, keeps it to those tracks: what already plays from its effects goes on
/// that way until playback starts again, so nothing jumps the moment a file is done.
pub fn swap(s: &Session, within: Option<&[Id]>) -> Option<(Session, Vec<Id>)> {
    if !s.tracks.iter().any(|t| t.pre_render) {
        return None;
    }
    let folder = shelf().folder.clone()?;
    let mut out = s.clone();
    let mut done = Vec::new();
    for t in s.tracks.iter() {
        let on = t.pre_render && within.is_none_or(|w| w.contains(&t.id));
        if !on || why_not(t).is_some() {
            continue;
        }
        let k = key(&alone(s, t));
        let path = file_of(&folder, k);
        let Ok(info) = crate::codecs::probe(&path) else {
            continue;
        };
        // Named by what it holds, so nothing restarts while that stays the same.
        let id = Id::from_u128(t.id.as_u128() ^ u128::from(k));
        let Some(track) = out.tracks.iter_mut().find(|x| x.id == t.id) else {
            continue;
        };
        track.clips = vec![whole_clip(id, info.length)];
        track.midi_clips.clear();
        (track.kind, track.instrument) = (TrackKind::Audio, None);
        track.effects = EffectChain::default();
        track
            .envelopes
            .retain(|e| !matches!(e.target, EnvelopeTarget::EffectParam { .. }));
        out.media.push(MediaRef {
            id,
            path,
            relative_path: None,
            sample_rate: info.sample_rate,
            channels: info.channels,
            length: info.length,
            stream: None,
        });
        done.push(t.id);
    }
    (!done.is_empty()).then_some((out, done))
}

fn whole_clip(media: Id, length: u64) -> crate::session::model::Clip {
    crate::session::model::Clip {
        extra: Default::default(),
        id: media,
        name: String::new(),
        media_id: media,
        start: 0,
        source_in: 0,
        source_out: length,
        gain_db: 0.0,
        muted: false,
        locked: false,
        color: None,
        fade_in: Default::default(),
        fade_out: Default::default(),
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
    }
}

/// Looks at the session after an edit, and has the files that are missing made. Cheap when no
/// track has its switch on.
pub fn look(s: &Session) {
    let on = s.tracks.iter().any(|t| t.pre_render);
    if !on {
        let mut all = shelf();
        if let Some((_, _, stop)) = &all.now {
            stop.store(true, Ordering::Relaxed);
        }
        all.seen = None;
        return;
    }
    let want: Vec<u64> = wanted(s).into_iter().map(|(_, k)| k).collect();
    let mut all = shelf();
    let Some(folder) = all.folder.clone() else {
        return;
    };
    let same = all.seen.as_ref().filter(|(_, _, was)| *was == want);
    let since = match same {
        Some((at, _, _)) => *at,
        // Nothing to do, and nobody at work who has to hear of the change.
        None if !all.busy
            && want
                .iter()
                .all(|k| all.failed.contains_key(k) || file_of(&folder, *k).is_file()) =>
        {
            return
        }
        None => Instant::now(),
    };
    all.seen = Some((since, s.clone(), want));
    if !all.busy {
        all.busy = true;
        std::thread::spawn(work);
    }
}

/// What the switch of `track` is doing now. None when it is off.
pub fn state(s: &Session, track: Id) -> Option<State> {
    let t = s.tracks.iter().find(|t| t.id == track && t.pre_render)?;
    if let Some(why) = why_not(t) {
        return Some(State::Live(why.into()));
    }
    let k = key(&alone(s, t));
    let all = shelf();
    if let Some(why) = all.failed.get(&k) {
        return Some(State::Live(why.clone()));
    }
    if let Ok(m) = std::fs::metadata(file_of(all.folder.as_ref()?, k)) {
        return Some(State::Ready(m.len()));
    }
    Some(match &all.now {
        Some((of, share, _)) if *of == k => State::Working(*share),
        _ => State::Waiting,
    })
}

/// Waits for the editing to pause, then makes one missing file after another.
fn work() {
    loop {
        let (folder, s) = {
            let mut all = shelf();
            let (Some((at, s, _)), Some(folder)) = (&all.seen, &all.folder) else {
                all.busy = false;
                return;
            };
            if at.elapsed() < SETTLE || held() {
                drop(all);
                std::thread::sleep(Duration::from_millis(200));
                continue;
            }
            (folder.clone(), s.clone())
        };
        let want = wanted(&s);
        let missing = want
            .iter()
            .find(|(_, k)| !file_of(&folder, *k).is_file() && !shelf().failed.contains_key(k));
        if let Some((only, k)) = missing {
            make(&folder, only, *k);
            continue;
        }
        let mut all = shelf();
        // Something changed meanwhile: look again.
        let had = want.iter().map(|(_, k)| *k);
        if all
            .seen
            .as_ref()
            .is_some_and(|(_, _, now)| !had.eq(now.iter().copied()))
        {
            continue;
        }
        // What was made from an earlier state of the track is not needed any more.
        let keep: Vec<_> = want.iter().map(|(_, k)| file_of(&folder, *k)).collect();
        // One that is still playing cannot go on Windows, and is tried again the next time.
        all.made
            .retain(|p| keep.contains(p) || std::fs::remove_file(p).is_err());
        for p in &keep {
            touch(p);
        }
        all.seen = None;
        all.busy = false;
        return;
    }
}

fn make(folder: &Path, only: &Session, k: u64) {
    let stop = Arc::new(AtomicBool::new(false));
    shelf().now = Some((k, 0, stop.clone()));
    let path = file_of(folder, k);
    let part = path.with_extension("part");
    let done = render(folder, only, &part, &stop, |share| {
        while held() && !stop.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(100));
        }
        let mut all = shelf();
        if let Some(n) = all.now.as_mut() {
            n.1 = share;
        }
        // An edit of this very track makes the file worthless: stop and start again.
        if !all.seen.as_ref().is_some_and(|(_, _, w)| w.contains(&k)) {
            stop.store(true, Ordering::Relaxed);
        }
    });
    let done = done.and_then(|whole| {
        if whole {
            std::fs::rename(&part, &path).map_err(|e| e.to_string())?;
        }
        Ok(whole)
    });
    let mut all = shelf();
    all.now = None;
    match done {
        Ok(true) => {
            all.made.insert(path);
        }
        Ok(false) => {
            let _ = std::fs::remove_file(&part);
        }
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            let said = format!("The file could not be made, so the effects run live. {e}");
            all.failed.insert(k, said);
        }
    }
}

/// Writes the file. False when it was stopped.
fn render(
    folder: &Path,
    only: &Session,
    to: &Path,
    stop: &AtomicBool,
    mut told: impl FnMut(u8),
) -> Result<bool, String> {
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let end = session_end(only) + TAIL_SECS * u64::from(only.sample_rate);
    let req = MixdownRequest {
        range: Some((0, end)),
        format: Some(OutputFormat {
            bit_depth: Some(32),
            ..OutputFormat::default()
        }),
        ..MixdownRequest::default()
    };
    let out = mixdown(only, &req, to, stop, |done, all| {
        told((done * 100 / all.max(1)).min(100) as u8);
    });
    out.map(|r| !r.cancelled).map_err(|e| e.to_string())
}

/// Marks a file as used today.
fn touch(p: &Path) {
    if let Ok(f) = std::fs::File::options().append(true).open(p) {
        let _ = f.set_modified(SystemTime::now());
    }
}

/// Takes away files that were not used for a while, and what a crash left half made.
fn drop_old(folder: &Path) {
    let all = std::fs::read_dir(folder).into_iter().flatten().flatten();
    for f in all {
        let path = f.path();
        let age = f.metadata().and_then(|m| m.modified()).ok();
        let age = age.and_then(|t| t.elapsed().ok()).unwrap_or_default();
        let half = path.extension().is_some_and(|e| e == "part");
        let limit = if half { 1 } else { KEEP_DAYS };
        if age > Duration::from_secs(limit * 24 * 60 * 60) {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::model::EffectSlot;

    fn gain(db: f64) -> EffectSlot {
        EffectSlot {
            id: Id::new_v4(),
            effect: "altaudio.gain".into(),
            enabled: true,
            params: [("gain".to_string(), db)].into(),
            preset: None,
            sidechain: None,
            plugin_state: None,
            data: None,
            position: None,
        }
    }

    /// A session with one track: half a second of a tone in a file, and a gain in its chain.
    fn session(dir: &Path) -> Session {
        let path = dir.join("tone.wav");
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 48_000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut w = hound::WavWriter::create(&path, spec).unwrap();
        for n in 0..24_000 {
            w.write_sample((n as f32 * 0.05).sin() * 0.3).unwrap();
        }
        w.finalize().unwrap();
        let mut s = Session::new("t", 48_000);
        let media = Id::new_v4();
        s.media.push(MediaRef {
            id: media,
            path,
            relative_path: None,
            sample_rate: 48_000,
            channels: 1,
            length: 24_000,
            stream: None,
        });
        let mut t = Track::new("Host", ChannelLayout::Mono);
        t.clips = vec![whole_clip(media, 24_000)];
        t.clips[0].id = Id::new_v4();
        t.effects.enabled = true;
        t.effects.slots.push(gain(6.0));
        t.volume_db = -3.0;
        t.pan = 40.0;
        t.pre_render = true;
        s.tracks = vec![t];
        s
    }

    fn sound(s: &Session, to: &Path) -> Vec<f32> {
        let req = MixdownRequest {
            range: Some((0, 48_000)),
            bit_depth: Some(32),
            ..MixdownRequest::default()
        };
        mixdown(s, &req, to, &AtomicBool::new(false), |_, _| {}).unwrap();
        let r = hound::WavReader::open(to).unwrap();
        r.into_samples::<f32>().map(|v| v.unwrap()).collect()
    }

    /// One test, since the folder is the program's one and only.
    #[test]
    fn the_file_sounds_like_the_effects_and_goes_out_of_use_with_an_edit() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = session(dir.path());
        let id = s.tracks[0].id;
        set_cache(dir.path());
        assert_eq!(state(&s, id), Some(State::Waiting));
        assert!(swap(&s, None).is_none());
        look(&s);
        let from = Instant::now();
        while !matches!(state(&s, id), Some(State::Ready(n)) if n > 0) {
            assert!(from.elapsed() < Duration::from_secs(60), "never made");
            std::thread::sleep(Duration::from_millis(50));
        }
        let (baked, which) = swap(&s, None).expect("plays its file");
        assert_eq!(which, vec![id]);
        assert!(baked.tracks[0].effects.slots.is_empty());
        let a = sound(&s, &dir.path().join("a.wav"));
        let b = sound(&baked, &dir.path().join("b.wav"));
        assert_eq!(a.len(), b.len());
        assert!(a.iter().any(|v| v.abs() > 0.2));
        let far = a.iter().zip(&b).map(|(x, y)| (x - y).abs());
        assert!(far.fold(0.0f32, f32::max) < 1e-4);

        // What plays from its effects goes on that way until playback starts again.
        assert!(swap(&s, Some(&[])).is_none());
        // The fader, the pan and the names of things do not matter.
        s.tracks[0].volume_db = 2.0;
        s.tracks[0].clips[0].name = "Other".into();
        assert!(swap(&s, None).is_some());
        // Read again from its file: other ids, the same track.
        let mut again = s.clone();
        again.media[0].id = Id::new_v4();
        again.tracks[0].clips[0].media_id = again.media[0].id;
        again.tracks[0].clips[0].id = Id::new_v4();
        assert!(swap(&again, None).is_some());
        // The effects do.
        s.tracks[0].clips[0].start = 100;
        assert!(swap(&s, None).is_none());
        s.tracks[0].clips[0].start = 0;
        assert!(swap(&s, None).is_some());
        s.tracks[0].effects.slots[0]
            .params
            .insert("gain".into(), 1.0);
        assert!(swap(&s, None).is_none());
        // Off, it says nothing.
        s.tracks[0].pre_render = false;
        assert_eq!(state(&s, id), None);
    }

    #[test]
    fn says_why_a_track_plays_live() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = session(dir.path());
        assert_eq!(why_not(&s.tracks[0]), None);
        s.tracks[0].effects.slots[0].sidechain = Some(Id::new_v4());
        assert!(why_not(&s.tracks[0]).unwrap().contains("another track"));
        s.tracks[0].effects.slots.clear();
        assert!(why_not(&s.tracks[0]).unwrap().contains("No effect"));
        s.tracks[0].clips.clear();
        assert!(why_not(&s.tracks[0]).unwrap().contains("no clips"));
    }

    #[test]
    fn ids_count_by_their_order() {
        let (a, b) = (Id::new_v4().to_string(), Id::new_v4().to_string());
        let text = |a: &str, b: &str| format!(r#"{{"x":"{a}","y":"{b}","z":"{a}"}}"#);
        assert_eq!(without_ids(&text(&a, &b)), without_ids(&text(&b, &a)));
        assert_ne!(without_ids(&text(&a, &b)), without_ids(&text(&a, &a)));
    }
}
