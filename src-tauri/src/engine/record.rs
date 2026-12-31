// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Recording: one file per armed track, from the input each track picked.
//!
//! Threads: each input device gets a thread that opens its stream. The
//! device callback only copies samples into a lock-free ring buffer;
//! the same thread drains the ring every few milliseconds and writes
//! each track's channels to its own 32-bit float WAV file.
//!
//! Sound from before Record: while an armed input is only open for its meter, the thread can keep
//! the last seconds of it in memory (`keep_secs`, off unless set). A take then begins with them,
//! and says how many frames they are (`Take::lead`), so its clip can start where Record was
//! pressed. Nothing of it reaches the disk unless a take starts.
//!
//! Input monitoring: targets marked `monitor` are also mixed to stereo
//! and sent to the default output, so the talent hears themselves (see
//! `monitor.rs`).
//! Software monitoring adds some delay (the device buffers plus about
//! 10 to 30 ms here); an interface's own direct monitoring has none.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};
use rtrb::{Consumer, Producer, RingBuffer};

use super::monitor::{Monitor, MonitorMix};
use crate::session::model::EffectChain;
use serde::{Deserialize, Serialize};

/// One thing to record: usually an armed track.
#[derive(Debug, Clone, Deserialize)]
pub struct RecordTarget {
    /// Who the take is for (a track id, or "wave" for the Waveform editor).
    pub key: String,
    /// The track's input: "Mono: <device> <n>", "Stereo: <device> <a>-<b>",
    /// "none", or None for the default input.
    pub input: Option<String>,
    /// 1 or 2: what the take holds when the input is the default.
    pub channels: u16,
    /// File name, without extension.
    pub name: String,
    /// Also play this input through the speakers.
    #[serde(default)]
    pub monitor: bool,
    /// The track's Voice Chain, which the player hears with `monitor`.
    #[serde(default)]
    pub chain: Option<EffectChain>,
    /// Seconds of the input to keep in memory while no take runs, for the front of the next one.
    #[serde(default)]
    pub keep_secs: f32,
}

/// The most that is ever kept from before Record, in seconds.
pub const KEEP_MAX: f32 = 30.0;

/// A finished take.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Take {
    pub key: String,
    pub path: PathBuf,
    pub sample_rate: u32,
    pub channels: u16,
    /// Frames written.
    pub length: u64,
    /// How many of them, at the front, are from before Record was pressed.
    pub lead: u64,
}

/// Which device and which of its channels (0-based) a target records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    /// None is the default input device.
    pub device: Option<String>,
    pub channels: Vec<usize>,
}

/// Works out a target's device and channels. None means "do not record".
pub fn route(input: Option<&str>, take_channels: u16) -> Option<Route> {
    let default = || Route {
        device: None,
        channels: if take_channels >= 2 {
            vec![0, 1]
        } else {
            vec![0]
        },
    };
    let Some(s) = input else {
        return Some(default());
    };
    if s == "none" {
        return None;
    }
    let parse = |rest: &str, stereo: bool| -> Option<Route> {
        let (name, chans) = rest.rsplit_once(' ')?;
        let channels = if stereo {
            let (a, b) = chans.split_once('-')?;
            vec![
                a.parse::<usize>().ok()?.checked_sub(1)?,
                b.parse::<usize>().ok()?.checked_sub(1)?,
            ]
        } else {
            vec![chans.parse::<usize>().ok()?.checked_sub(1)?]
        };
        Some(Route {
            device: Some(name.to_string()),
            channels,
        })
    };
    if let Some(rest) = s.strip_prefix("Mono: ") {
        return parse(rest, false).or_else(|| Some(default()));
    }
    if let Some(rest) = s.strip_prefix("Stereo: ") {
        return parse(rest, true).or_else(|| Some(default()));
    }
    Some(default())
}

/// Writes one device's interleaved input to each take's file.
pub struct TakeWriter {
    takes: Vec<(
        Take,
        Vec<usize>,
        hound::WavWriter<std::io::BufWriter<std::fs::File>>,
    )>,
    device_channels: usize,
    rate: u64,
    /// Frames written since the files were last whole on the disk.
    loose: u64,
}

/// Sets the lengths in a WAV file's header to what the file holds, after a write that failed. It
/// writes over what is there, so it works on a full disk. Returns how many frames there are.
fn mend(path: &Path, channels: u16) -> Result<u64, String> {
    use std::io::{Read, Seek, SeekFrom, Write};
    let said = |e: std::io::Error| e.to_string();
    let open = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path);
    let mut f = open.map_err(said)?;
    let size = f.metadata().map_err(said)?.len();
    let mut at = 12;
    loop {
        let mut head = [0; 8];
        f.seek(SeekFrom::Start(at)).map_err(said)?;
        f.read_exact(&mut head).map_err(said)?;
        at += 8;
        if &head[..4] == b"data" {
            break;
        }
        at += u64::from(u32::from_le_bytes([head[4], head[5], head[6], head[7]]));
    }
    // 32-bit float samples.
    let frame = u64::from(channels.max(1)) * 4;
    let frames = size.saturating_sub(at) / frame;
    if frames == 0 {
        return Err("nothing was written".into());
    }
    let long = |n: u64| u32::try_from(n).unwrap_or(u32::MAX).to_le_bytes();
    f.set_len(at + frames * frame).map_err(said)?;
    f.seek(SeekFrom::Start(4)).map_err(said)?;
    f.write_all(&long(at + frames * frame - 8)).map_err(said)?;
    f.seek(SeekFrom::Start(at - 4)).map_err(said)?;
    f.write_all(&long(frames * frame)).map_err(said)?;
    f.sync_all().map_err(said)?;
    Ok(frames)
}

impl TakeWriter {
    pub fn create(
        dir: &Path,
        targets: &[(RecordTarget, Vec<usize>)],
        rate: u32,
        device_channels: usize,
    ) -> Result<Self, String> {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let mut takes = Vec::new();
        for (t, chans) in targets {
            let channels = chans.len().clamp(1, 2) as u16;
            let path = crate::export::mixdown::unique_path(dir, &t.name, "wav");
            let spec = hound::WavSpec {
                channels,
                sample_rate: rate,
                bits_per_sample: 32,
                sample_format: hound::SampleFormat::Float,
            };
            let w = hound::WavWriter::create(&path, spec).map_err(|e| e.to_string())?;
            takes.push((
                Take {
                    key: t.key.clone(),
                    path,
                    sample_rate: rate,
                    channels,
                    length: 0,
                    lead: 0,
                },
                chans.clone(),
                w,
            ));
        }
        Ok(Self {
            takes,
            device_channels: device_channels.max(1),
            rate: u64::from(rate.max(1)),
            loose: 0,
        })
    }

    /// Writes whole frames from `interleaved`. Channels the device does
    /// not have record silence.
    pub fn push(&mut self, interleaved: &[f32]) -> Result<(), String> {
        let n = self.device_channels;
        for frame in interleaved.chunks_exact(n) {
            for (take, chans, w) in &mut self.takes {
                for &c in chans.iter() {
                    w.write_sample(frame.get(c).copied().unwrap_or(0.0))
                        .map_err(|e| e.to_string())?;
                }
                take.length += 1;
            }
        }
        // Once a second the files are made whole, header too, so one that is never finished
        // (a crash, a power cut) still opens with all but the last second.
        self.loose += (interleaved.len() / n) as u64;
        if self.loose >= self.rate {
            self.loose = 0;
            for (_, _, w) in &mut self.takes {
                w.flush().map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    /// Writes what was kept from before Record. Called once, before anything else is written. A
    /// take gets what its own target asked for, however much there is for another.
    pub fn push_before(&mut self, kept: &Before) -> Result<(), String> {
        for (take, chans, w) in &mut self.takes {
            let have = kept.frames();
            let want = kept.wants.get(&take.key).map_or(0, |w| (*w).min(have));
            // A channel the device does not have is silence, as in the rest of the take.
            let at: Vec<Option<usize>> = chans.iter().map(|c| kept.place(*c)).collect();
            for n in have - want..have {
                for i in &at {
                    w.write_sample(i.map_or(0.0, |i| kept.sample(n, i)))
                        .map_err(|e| e.to_string())?;
                }
            }
            take.length += want as u64;
            take.lead = want as u64;
        }
        Ok(())
    }

    /// Closes the files. One that cannot be written to the end keeps what did arrive, and takes
    /// none of the others with it. An error only when nothing of any take is left.
    pub fn finish(self) -> Result<Vec<Take>, String> {
        let mut out = Vec::new();
        let mut err = None;
        for (mut take, _, w) in self.takes {
            if let Err(e) = w.finalize() {
                match mend(&take.path, take.channels) {
                    Ok(frames) => {
                        take.length = frames;
                        take.lead = take.lead.min(frames);
                    }
                    Err(_) => {
                        err.get_or_insert(e.to_string());
                        continue;
                    }
                }
            }
            out.push(take);
        }
        match err {
            Some(e) if out.is_empty() => Err(e),
            _ => Ok(out),
        }
    }
}

/// The last seconds of the inputs that ask for it, kept in memory while no take runs. Only the
/// channels that are asked for are kept.
pub struct Before {
    /// The device channels kept, in the order they are in a kept frame.
    chans: Vec<usize>,
    /// The frames each target asked for.
    wants: HashMap<String, usize>,
    /// Frames, oldest first.
    kept: std::collections::VecDeque<f32>,
    device_channels: usize,
    most: usize,
}

impl Before {
    /// None when no target asks for it.
    pub fn new(
        targets: &[(RecordTarget, Vec<usize>)],
        rate: u32,
        device_channels: usize,
    ) -> Option<Self> {
        let mut chans = Vec::new();
        let mut wants = HashMap::new();
        for (t, c) in targets {
            // What is not a number becomes no frames below.
            let secs = t.keep_secs.clamp(0.0, KEEP_MAX);
            let frames = (f64::from(secs) * f64::from(rate)).round() as usize;
            if frames == 0 {
                continue;
            }
            wants.insert(t.key.clone(), frames);
            for &c in c {
                if c < device_channels && !chans.contains(&c) {
                    chans.push(c);
                }
            }
        }
        let most = wants
            .values()
            .copied()
            .max()
            .filter(|_| !chans.is_empty())?;
        Some(Self {
            chans,
            wants,
            kept: Default::default(),
            device_channels: device_channels.max(1),
            most,
        })
    }

    /// Adds whole frames, and lets the oldest go.
    pub fn push(&mut self, interleaved: &[f32]) {
        for frame in interleaved.chunks_exact(self.device_channels) {
            self.kept.extend(
                self.chans
                    .iter()
                    .map(|c| frame.get(*c).copied().unwrap_or(0.0)),
            );
        }
        let over = self.frames().saturating_sub(self.most);
        self.kept.drain(..over * self.chans.len());
    }

    pub fn frames(&self) -> usize {
        self.kept.len() / self.chans.len()
    }

    pub fn clear(&mut self) {
        self.kept.clear();
    }

    /// Where a device channel is in each kept frame.
    fn place(&self, channel: usize) -> Option<usize> {
        self.chans.iter().position(|c| *c == channel)
    }

    fn sample(&self, frame: usize, place: usize) -> f32 {
        let at = frame * self.chans.len() + place;
        self.kept.get(at).copied().unwrap_or(0.0)
    }
}

/// Frames per live waveform block. Same as the finest level of the
/// finished file's peak cache, so what is drawn while recording is the
/// data the finished waveform will use.
pub const LIVE_BLOCK: usize = 32;

/// Live level and waveform for one target, filled by the disk thread.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Live {
    /// Peak since the last status call, 0 to 1.
    pub peak: f32,
    /// Channels per block (1 or 2).
    pub channels: usize,
    /// Per block of [`LIVE_BLOCK`] frames since the last call, per channel:
    /// min then max as 16-bit values, scaled and rounded as the peak cache does.
    pub blocks: Vec<i16>,
}

/// One target's running block: its device channels and each channel's min and max so far.
struct Tap {
    key: String,
    chans: Vec<usize>,
    lo: Vec<f32>,
    hi: Vec<f32>,
    count: usize,
}

/// Measures each target's channels for meters and the live waveform.
pub struct LiveTap {
    taps: Vec<Tap>,
    device_channels: usize,
}

impl LiveTap {
    pub fn new(targets: &[(RecordTarget, Vec<usize>)], device_channels: usize) -> Self {
        Self {
            taps: targets
                .iter()
                .map(|(t, c)| Tap {
                    key: t.key.clone(),
                    chans: c.iter().copied().take(2).collect(),
                    lo: vec![f32::MAX; c.len().min(2)],
                    hi: vec![f32::MIN; c.len().min(2)],
                    count: 0,
                })
                .collect(),
            device_channels: device_channels.max(1),
        }
    }

    /// Adds whole frames; finished blocks and peaks go into `live`.
    pub fn push(&mut self, interleaved: &[f32], live: &mut HashMap<String, Live>) {
        let n = self.device_channels;
        for tap in &mut self.taps {
            let entry = live.entry(tap.key.clone()).or_default();
            entry.channels = tap.chans.len();
            for frame in interleaved.chunks_exact(n) {
                for (k, &c) in tap.chans.iter().enumerate() {
                    let v = frame.get(c).copied().unwrap_or(0.0);
                    tap.lo[k] = tap.lo[k].min(v);
                    tap.hi[k] = tap.hi[k].max(v);
                    entry.peak = entry.peak.max(v.abs());
                }
                tap.count += 1;
                if tap.count == LIVE_BLOCK {
                    for k in 0..tap.chans.len() {
                        entry.blocks.push(crate::peaks::to_i16(tap.lo[k]));
                        entry.blocks.push(crate::peaks::to_i16(tap.hi[k]));
                        tap.lo[k] = f32::MAX;
                        tap.hi[k] = f32::MIN;
                    }
                    tap.count = 0;
                }
            }
        }
    }
}

struct Shared {
    stop: AtomicBool,
    /// Why monitoring could not start, if it could not.
    monitor_note: Mutex<Option<String>>,
    live: Mutex<HashMap<String, Live>>,
    /// Frames captured by the first device, for the elapsed time.
    frames: AtomicU64,
    rate: AtomicU32,
    /// Input peak since the last status call, as f32 bits.
    peak: AtomicU32,
    overruns: AtomicU64,
    /// Inputs that stopped sending sound while open.
    lost: Mutex<Vec<String>>,
    /// Why a take could not be written further, if one could not.
    broke: Mutex<Option<String>>,
    /// The highest sample each target has had since its take began. Only what is recorded is in
    /// it: an input can be open for its meter alone.
    loudest: Mutex<HashMap<String, f32>>,
    /// Seconds kept so far from before Record, by target.
    kept: Mutex<HashMap<String, f32>>,
}

impl Shared {
    fn set_lost(&self, name: &str, lost: bool) {
        if let Ok(mut all) = self.lost.lock() {
            all.retain(|n| n != name);
            if lost {
                all.push(name.to_string());
            }
        }
    }
}

/// An input that has sent nothing for this long has stopped: it was unplugged, or its driver did.
const STALLED: Duration = Duration::from_secs(2);
/// How often a lost input is looked for again.
const RETRY: Duration = Duration::from_secs(3);
/// A target below this (about -66 dBFS) this long into a take gets no sound at all.
const SILENT_PEAK: f32 = 0.0005;
const SILENT_AFTER_SECS: f64 = 5.0;

/// Says which inputs went away, and what to do about it. None when none did.
fn lost_note(lost: &[String]) -> Option<String> {
    let who = match lost {
        [] => return None,
        [one] => format!("\"{one}\" stopped sending sound."),
        many => format!("{} inputs stopped sending sound.", many.len()),
    };
    Some(format!(
        "{who} Everything up to there is saved. Plug it in again and the take goes on, or stop the recording."
    ))
}

/// Sent to a running input thread to start or finish a take without closing its streams.
enum Cmd {
    Begin {
        dir: PathBuf,
        /// New file name per target key. A target that is not here is not recorded.
        names: HashMap<String, String>,
        /// This input's frames are the take's elapsed time.
        clock: bool,
        ack: mpsc::Sender<Result<(), String>>,
    },
    End {
        reply: mpsc::Sender<Result<Vec<Take>, String>>,
    },
    /// The Voice Chains as they are now, by target key.
    Chains(Arc<HashMap<String, EffectChain>>),
}

struct Running {
    shared: Arc<Shared>,
    /// False when only metering armed inputs.
    writing: bool,
    threads: Vec<JoinHandle<Result<Vec<Take>, String>>>,
    /// One sender per thread, in the same order.
    cmds: Vec<mpsc::Sender<Cmd>>,
    /// What the open streams were set up for (see [`signature`]).
    signature: Vec<String>,
    /// The targets of each thread, in the same order.
    keys: Vec<Vec<String>>,
}

/// The monitored targets' Voice Chains.
fn chains_of<'a>(
    targets: impl Iterator<Item = &'a RecordTarget>,
) -> Arc<HashMap<String, EffectChain>> {
    let chain = |t: &RecordTarget| (t.key.clone(), t.chain.clone().unwrap_or_default());
    Arc::new(targets.filter(|t| t.monitor).map(chain).collect())
}

impl Running {
    /// Passes the Voice Chains on to what the player hears.
    fn follow(&self, chains: Arc<HashMap<String, EffectChain>>) {
        if !chains.is_empty() {
            for tx in &self.cmds {
                let _ = tx.send(Cmd::Chains(chains.clone()));
            }
        }
    }

    /// Finishes the take on every thread and leaves the streams open.
    fn end(&self) -> Result<Vec<Take>, String> {
        let mut replies = Vec::new();
        for tx in &self.cmds {
            let (a, b) = mpsc::channel();
            if tx.send(Cmd::End { reply: a }).is_ok() {
                replies.push(b);
            }
        }
        let mut takes = Vec::new();
        let mut first_err = None;
        for b in replies {
            match b.recv_timeout(Duration::from_secs(10)) {
                Ok(Ok(v)) => takes.extend(v),
                Ok(Err(e)) => first_err = first_err.or(Some(e)),
                Err(_) => {
                    first_err =
                        first_err.or(Some("The recording thread stopped unexpectedly.".into()))
                }
            }
        }
        match first_err {
            Some(e) if takes.is_empty() => Err(e),
            _ => Ok(takes),
        }
    }

    /// Starts a take on every thread without reopening anything. On any
    /// failure the take is abandoned and its files removed.
    fn begin(&self, dir: &Path, names: &HashMap<String, String>) -> Result<(), String> {
        let mut acks = Vec::new();
        let mut err = None;
        let takes = |keys: &Vec<String>| keys.iter().any(|k| names.contains_key(k));
        let clock = self.keys.iter().position(takes);
        for (i, tx) in self.cmds.iter().enumerate() {
            let (a, b) = mpsc::channel();
            let cmd = Cmd::Begin {
                dir: dir.to_path_buf(),
                names: names.clone(),
                clock: clock == Some(i),
                ack: a,
            };
            if tx.send(cmd).is_err() {
                err = Some("The audio input closed.".to_string());
                break;
            }
            acks.push(b);
        }
        for b in acks {
            match b.recv_timeout(Duration::from_secs(5)) {
                Ok(Ok(())) => {}
                Ok(Err(e)) => err = err.or(Some(e)),
                Err(_) => err = err.or(Some("The audio input did not respond.".to_string())),
            }
        }
        match err {
            None => Ok(()),
            Some(e) => {
                if let Ok(v) = self.end() {
                    for take in v {
                        let _ = std::fs::remove_file(&take.path);
                    }
                }
                Err(e)
            }
        }
    }
}

/// What a set of open input streams was built for, a line for each target: device, channels,
/// monitoring and how much is kept from before Record, but not the file names or the Voice
/// Chains. When all that is to be recorded is among them, Record starts a take on the streams
/// already open.
fn signature(groups: &[DeviceGroup]) -> Vec<String> {
    let of = |d: &Option<String>, (t, c): &(RecordTarget, Vec<usize>)| {
        format!(
            "{d:?}:{}|{:?}|{}|{}|{:?}|{}",
            t.key, t.input, t.channels, t.monitor, c, t.keep_secs
        )
    };
    let all = groups
        .iter()
        .flat_map(|(d, list)| list.iter().map(move |t| of(d, t)));
    all.collect()
}

/// One input device and the targets (with their channels) it feeds.
type DeviceGroup = (Option<String>, Vec<(RecordTarget, Vec<usize>)>);

/// Recording state, as the interface shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordStatus {
    pub recording: bool,
    /// Armed inputs are open for their meters, without recording.
    pub monitoring: bool,
    /// Device sample rate of the first input.
    pub rate: u32,
    /// Per target: level and new live waveform blocks.
    pub live: HashMap<String, Live>,
    pub seconds: f64,
    /// Input peak since the last call, 0 to 1.
    pub peak: f32,
    pub overruns: u64,
    /// Set when input monitoring was asked for but could not start.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub monitor_note: Option<String>,
    /// Set while recording when an input stopped sending sound.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lost_note: Option<String>,
    /// Targets that have had no sound at all, some seconds into the take.
    pub silent: Vec<String>,
    /// Seconds in memory from before Record, by target. Empty while a take runs.
    pub kept: HashMap<String, f32>,
}

#[derive(Default)]
pub struct Recorder {
    current: Mutex<Option<Running>>,
}

impl Recorder {
    /// Starts recording every target that has an input into `dir`. With
    /// no `dir`, only opens the inputs for their meters.
    pub fn start(&self, targets: Vec<RecordTarget>, dir: Option<PathBuf>) -> Result<(), String> {
        // Only listening to the inputs is not recording.
        let writes = dir.is_some();
        self.start_all(targets, dir)?;
        if writes {
            crate::prerender::hold(crate::prerender::RECORDING, true);
        }
        Ok(())
    }

    fn start_all(&self, targets: Vec<RecordTarget>, dir: Option<PathBuf>) -> Result<(), String> {
        let mut cur = self.current.lock().map_err(|e| e.to_string())?;
        if cur.as_ref().is_some_and(|r| r.writing) {
            return Err("Already recording.".into());
        }
        let names: HashMap<String, String> = targets
            .iter()
            .map(|t| (t.key.clone(), t.name.clone()))
            .collect();
        let writing = dir.is_some();
        // Group targets by device.
        let mut groups: Vec<DeviceGroup> = Vec::new();
        for t in targets {
            let Some(r) = route(t.input.as_deref(), t.channels) else {
                continue;
            };
            match groups.iter_mut().find(|(d, _)| *d == r.device) {
                Some((_, v)) => v.push((t, r.channels)),
                None => groups.push((r.device, vec![(t, r.channels)])),
            }
        }
        let sig = signature(&groups);
        // Inputs already open for these same tracks: keep them. Closing and
        // reopening an interface is slow on some systems and loses the first
        // moments of the take.
        if let Some(r) = cur.as_mut() {
            // More inputs may be open than are recorded: those that only show their level.
            let same = match writing {
                true => sig.iter().all(|s| r.signature.contains(s)),
                false => r.signature == sig,
            };
            if same && !groups.is_empty() {
                r.follow(chains_of(groups.iter().flat_map(|g| &g.1).map(|t| &t.0)));
                match dir.as_deref() {
                    None => return Ok(()),
                    Some(d) => {
                        if r.begin(d, &names).is_ok() {
                            r.writing = true;
                            return Ok(());
                        }
                    }
                }
            }
        }
        // Otherwise close the meters first (some systems open an input only
        // once) and open fresh.
        if let Some(r) = cur.take() {
            r.shared.stop.store(true, Ordering::SeqCst);
            for t in r.threads {
                let _ = t.join();
            }
        }
        if groups.is_empty() {
            return Err("No armed track has an input. Pick one on the track's input menu.".into());
        }
        let shared = Arc::new(Shared {
            stop: AtomicBool::new(false),
            monitor_note: Mutex::new(None),
            live: Mutex::new(HashMap::new()),
            frames: AtomicU64::new(0),
            rate: AtomicU32::new(0),
            peak: AtomicU32::new(0),
            overruns: AtomicU64::new(0),
            lost: Mutex::new(Vec::new()),
            broke: Mutex::new(None),
            loudest: Mutex::new(HashMap::new()),
            kept: Mutex::new(HashMap::new()),
        });
        let keys = |g: &DeviceGroup| g.1.iter().map(|(t, _)| t.key.clone()).collect();
        let keys: Vec<Vec<String>> = groups.iter().map(keys).collect();
        let mut threads = Vec::new();
        let mut cmds = Vec::new();
        for (i, (device, list)) in groups.into_iter().enumerate() {
            let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
            let (cmd_tx, cmd_rx) = mpsc::channel::<Cmd>();
            let s = shared.clone();
            let dir = dir.clone();
            let first = i == 0;
            let handle = thread::Builder::new()
                .name("record".into())
                .spawn(move || run(device, list, dir, s, first, ready_tx, cmd_rx))
                .map_err(|e| e.to_string())?;
            match ready_rx.recv_timeout(Duration::from_secs(5)) {
                Ok(Ok(())) => {
                    threads.push(handle);
                    cmds.push(cmd_tx);
                }
                Ok(Err(e)) => {
                    shared.stop.store(true, Ordering::SeqCst);
                    let _ = handle.join();
                    for t in threads {
                        let _ = t.join();
                    }
                    return Err(e);
                }
                Err(_) => {
                    shared.stop.store(true, Ordering::SeqCst);
                    for t in threads {
                        let _ = t.join();
                    }
                    return Err("The audio input did not respond.".into());
                }
            }
        }
        *cur = Some(Running {
            shared,
            writing,
            threads,
            cmds,
            signature: sig,
            keys,
        });
        Ok(())
    }

    /// The monitored targets' Voice Chains changed: what the player hears follows, also during a
    /// take. Nothing else about `targets` is looked at.
    pub fn follow(&self, targets: &[RecordTarget]) {
        if let Some(r) = self.current.lock().ok().as_ref().and_then(|c| c.as_ref()) {
            r.follow(chains_of(targets.iter()));
        }
    }

    /// Closes the meters, if only metering. Recording is left alone.
    pub fn stop_monitor(&self) {
        let Ok(mut cur) = self.current.lock() else {
            return;
        };
        if cur.as_ref().is_some_and(|r| !r.writing) {
            if let Some(r) = cur.take() {
                r.shared.stop.store(true, Ordering::SeqCst);
                for t in r.threads {
                    let _ = t.join();
                }
            }
        }
    }

    /// Stops and returns the takes.
    pub fn stop(&self) -> Result<Vec<Take>, String> {
        crate::prerender::hold(crate::prerender::RECORDING, false);
        let mut cur = self.current.lock().map_err(|e| e.to_string())?;
        let mut takes = Vec::new();
        let mut first_err = None;
        // Finish the take but leave the inputs open for their meters.
        if let Some(r) = cur.as_mut() {
            if r.writing {
                r.writing = false;
                let res = r.end();
                if res.is_ok() && !r.threads.iter().any(|t| t.is_finished()) {
                    return res;
                }
                // A thread is unhealthy, or ended when it could not write on: close everything
                // and take what each still has. The interface reopens the meters.
                match res {
                    Ok(v) => takes = v,
                    Err(e) => first_err = Some(e),
                }
            }
        }
        let Some(r) = cur.take() else {
            return Ok(takes);
        };
        r.shared.stop.store(true, Ordering::SeqCst);
        for t in r.threads {
            match t.join() {
                Ok(Ok(v)) => takes.extend(v),
                Ok(Err(e)) => first_err = first_err.or(Some(e)),
                Err(_) => {
                    first_err =
                        first_err.or(Some("The recording thread stopped unexpectedly.".into()))
                }
            }
        }
        match first_err {
            Some(e) if takes.is_empty() => Err(e),
            _ => Ok(takes),
        }
    }

    pub fn status(&self) -> RecordStatus {
        let idle = RecordStatus {
            recording: false,
            monitoring: false,
            rate: 0,
            live: HashMap::new(),
            seconds: 0.0,
            peak: 0.0,
            overruns: 0,
            monitor_note: None,
            lost_note: None,
            silent: Vec::new(),
            kept: HashMap::new(),
        };
        let Ok(cur) = self.current.lock() else {
            return idle;
        };
        let Some(r) = cur.as_ref() else {
            return idle;
        };
        let rate = r.shared.rate.load(Ordering::Relaxed).max(1);
        let mut live = r
            .shared
            .live
            .lock()
            .map(|mut m| std::mem::take(&mut *m))
            .unwrap_or_default();
        if let (true, Ok(taken)) = (r.writing, r.shared.loudest.lock()) {
            // An input open only for its meter draws no take.
            for (_, l) in live.iter_mut().filter(|(k, _)| !taken.contains_key(*k)) {
                l.blocks.clear();
            }
        }
        let seconds = r.shared.frames.load(Ordering::Relaxed) as f64 / f64::from(rate);
        let lost = r.shared.lost.lock().map(|l| l.clone());
        let broke = r.shared.broke.lock().ok().and_then(|b| b.clone());
        let broke = broke.filter(|_| r.writing);
        let silent = match r.shared.loudest.lock() {
            Ok(all) if r.writing && seconds >= SILENT_AFTER_SECS => {
                let quiet = all.iter().filter(|(_, v)| **v < SILENT_PEAK);
                quiet.map(|(k, _)| k.clone()).collect()
            }
            _ => Vec::new(),
        };
        RecordStatus {
            recording: r.writing,
            monitoring: !r.writing,
            rate,
            live,
            seconds,
            peak: f32::from_bits(r.shared.peak.swap(0, Ordering::Relaxed)),
            overruns: r.shared.overruns.load(Ordering::Relaxed),
            monitor_note: r.shared.monitor_note.lock().ok().and_then(|n| n.clone()),
            lost_note: broke
                .or_else(|| lost.ok().and_then(|l| lost_note(&l)).filter(|_| r.writing)),
            silent,
            kept: match r.writing {
                true => HashMap::new(),
                false => r.shared.kept.lock().map(|k| k.clone()).unwrap_or_default(),
            },
        }
    }
}

/// Inputs named with this prefix record what the computer plays (system
/// audio): a call, a video, anything coming out of that output. Windows
/// only, where the system supports it directly.
pub const SYSTEM_AUDIO_PREFIX: &str = "System audio: ";

/// The device for `name`, and whether it captures system audio.
fn find_device(name: Option<&str>) -> Result<(cpal::Device, bool), String> {
    let host = crate::engine::host::host();
    match name {
        None => host
            .default_input_device()
            .map(|d| (d, false))
            .ok_or_else(|| {
                "No audio input found. Plug in a microphone or pick an input on the track."
                    .to_string()
            }),
        Some(n) => {
            if let Some(out) = n.strip_prefix(SYSTEM_AUDIO_PREFIX) {
                if !cfg!(windows) {
                    return Err("Recording system audio works on Windows only for now.".into());
                }
                return host
                    .output_devices()
                    .map_err(|e| e.to_string())?
                    .find(|d| d.description().ok().is_some_and(|x| x.name() == out))
                    .map(|d| (d, true))
                    .ok_or_else(|| format!("The output \"{out}\" is not connected."));
            }
            host.input_devices()
                .map_err(|e| e.to_string())?
                .find(|d| d.description().ok().is_some_and(|x| x.name() == n))
                .map(|d| (d, false))
                .ok_or_else(|| format!("The input \"{n}\" is not connected."))
        }
    }
}

/// Frames of silence to add so a system-audio take keeps time. Windows
/// sends nothing while nothing plays, so without this the quiet parts
/// would vanish and the take would drift out of sync with the mics. Pads
/// only once more than 100 ms is missing, and stops 50 ms short so the
/// sound arriving next is never pushed late.
fn silence_to_add(elapsed_frames: u64, got_frames: u64, rate: u32) -> u64 {
    let behind = elapsed_frames.saturating_sub(got_frames);
    if behind > u64::from(rate) / 10 {
        behind - u64::from(rate) / 20
    } else {
        0
    }
}

/// Writes `pad` frames of silence into the take, when there is one. `quiet` is what was written.
fn pad_take(
    writer: Option<&mut TakeWriter>,
    quiet: &mut Vec<f32>,
    pad: u64,
    channels: usize,
) -> Result<(), String> {
    quiet.clear();
    quiet.resize(pad as usize * channels, 0.0);
    writer.map_or(Ok(()), |w| w.push(quiet))
}

fn run(
    device: Option<String>,
    targets: Vec<(RecordTarget, Vec<usize>)>,
    dir: Option<PathBuf>,
    shared: Arc<Shared>,
    first: bool,
    ready: mpsc::Sender<Result<(), String>>,
    cmds: mpsc::Receiver<Cmd>,
) -> Result<Vec<Take>, String> {
    let fail = |e: String| {
        let _ = ready.send(Err(e.clone()));
        Err(e)
    };
    let (dev, loopback) = match find_device(device.as_deref()) {
        Ok(d) => d,
        Err(e) => return fail(e),
    };
    let config = if loopback {
        dev.default_output_config()
    } else {
        dev.default_input_config()
    };
    let supported = match config {
        Ok(c) => c,
        Err(e) => return fail(format!("The audio input is not available: {e}")),
    };
    let format = supported.sample_format();
    let config: StreamConfig =
        super::host::with_buffer(supported.config(), supported.buffer_size());
    let rate = config.sample_rate;
    let channels = usize::from(config.channels);
    let mut writer = match dir {
        Some(d) => match TakeWriter::create(&d, &targets, rate, channels) {
            Ok(w) => Some(w),
            Err(e) => return fail(format!("Could not create the recording file: {e}")),
        },
        None => None,
    };
    if let (Some(_), Ok(mut top)) = (&writer, shared.loudest.lock()) {
        top.extend(targets.iter().map(|(t, _)| (t.key.clone(), 0.0)));
    }
    // What is kept from before Record, while there is no take.
    let mut before = Before::new(&targets, rate, channels);
    let clock = std::cell::Cell::new(first);
    let mut tap = LiveTap::new(&targets, channels);
    let broken = Arc::new(AtomicBool::new(false));
    let opened = open_input(&dev, config, format, &shared, &broken);
    let (stream, mut consumer) = match opened {
        Ok(s) => s,
        Err(e) => {
            return fail(format!(
                "Could not open the input: {e}.{}",
                super::host::buffer_hint()
            ))
        }
    };
    let mut stream = Some(stream);
    if first {
        shared.rate.store(rate, Ordering::Relaxed);
    }
    let _ = ready.send(Ok(()));

    // Input monitoring. A system-audio take is already what the speakers
    // play, so it is never sent back to them.
    let mix = if loopback {
        None
    } else {
        MonitorMix::new(&targets, channels, rate)
    };
    // An ASIO driver opens for one program at a time, so ASIO monitoring
    // plays on the input's own driver.
    let input_name = dev.description().ok().map(|d| d.name().to_string());
    let mut monitor: Option<(Monitor, cpal::Stream)> = None;
    let mut chains: Option<Arc<HashMap<String, EffectChain>>> = None;
    if let Some(mix) = mix {
        match open_monitor(rate, input_name.as_deref()) {
            Ok((out, stream)) => {
                let s = shared.clone();
                let note = move |why: String| {
                    if let Ok(mut n) = s.monitor_note.lock() {
                        *n = Some(why);
                    }
                };
                monitor = Monitor::start(mix, out, note).map(|m| (m, stream));
            }
            Err(e) => {
                if let Ok(mut n) = shared.monitor_note.lock() {
                    *n = Some(e);
                }
            }
        }
    }
    let mut block = vec![0f32; 4096 * channels];
    let mut drain = |consumer: &mut Consumer<f32>,
                     writer: &mut Option<TakeWriter>,
                     before: &mut Option<Before>,
                     tap: &mut LiveTap,
                     monitor: &mut Option<(Monitor, cpal::Stream)>|
     -> Result<u64, String> {
        let mut frames = 0u64;
        loop {
            let n = consumer.slots().min(block.len()) / channels * channels;
            if n == 0 {
                return Ok(frames);
            }
            frames += (n / channels) as u64;
            for v in block[..n].iter_mut() {
                *v = consumer.pop().unwrap_or(0.0);
            }
            if let Some(w) = writer.as_mut() {
                w.push(&block[..n])?;
                if clock.get() {
                    shared
                        .frames
                        .fetch_add((n / channels) as u64, Ordering::Relaxed);
                }
            } else if let Some(b) = before.as_mut() {
                b.push(&block[..n]);
            }
            if let Ok(mut live) = shared.live.lock() {
                tap.push(&block[..n], &mut live);
                if let (true, Ok(mut top)) = (writer.is_some(), shared.loudest.lock()) {
                    for (t, _) in &targets {
                        let now = live.get(&t.key).map_or(0.0, |l| l.peak);
                        if let Some(high) = top.get_mut(&t.key) {
                            *high = high.max(now);
                        }
                    }
                }
            }
            if let Some((m, _)) = monitor.as_ref() {
                m.push(&block[..n]);
            }
        }
    };
    let mut started = Instant::now();
    let mut got = 0u64;
    let mut quiet = Vec::new();
    let mut result = Ok(0);
    let mut no_writer: Option<TakeWriter> = None;
    // When sound last came, and when a lost input was last looked for.
    let mut heard = Instant::now();
    let mut looked = Instant::now();
    let mut lost = false;
    // When system audio last came, and the silence kept since.
    let mut came = Instant::now();
    let mut padded = 0u64;
    let called = input_name
        .clone()
        .or_else(|| device.clone())
        .unwrap_or_else(|| "The input".into());
    while !shared.stop.load(Ordering::SeqCst) {
        // Start or finish a take without closing the streams.
        while let Ok(cmd) = cmds.try_recv() {
            match cmd {
                Cmd::Begin {
                    dir,
                    names,
                    clock: is_clock,
                    ack,
                } => {
                    // Whatever arrived before now is not part of the take, only of what is kept
                    // from before it.
                    if let Err(e) = drain(
                        &mut consumer,
                        &mut no_writer,
                        &mut before,
                        &mut tap,
                        &mut monitor,
                    ) {
                        let _ = ack.send(Err(e.clone()));
                        result = Err(e);
                        break;
                    }
                    let mut named = targets.clone();
                    for (t, _) in named.iter_mut() {
                        if let Some(n) = names.get(&t.key) {
                            t.name = n.clone();
                        }
                    }
                    named.retain(|(t, _)| names.contains_key(&t.key));
                    clock.set(is_clock);
                    if is_clock {
                        shared.rate.store(rate, Ordering::Relaxed);
                    }
                    if let Ok(mut top) = shared.loudest.lock() {
                        for (t, _) in &targets {
                            top.remove(&t.key);
                        }
                    }
                    // An input that is not recorded is not missed.
                    shared.set_lost(&called, lost && !named.is_empty());
                    if named.is_empty() {
                        // This input only shows its level.
                        let _ = ack.send(Ok(()));
                        continue;
                    }
                    match TakeWriter::create(&dir, &named, rate, channels) {
                        Ok(w) => {
                            writer = Some(w);
                            started = Instant::now();
                            got = 0;
                            if clock.get() {
                                shared.frames.store(0, Ordering::Relaxed);
                            }
                            if let (Ok(mut top), Ok(mut live)) =
                                (shared.loudest.lock(), shared.live.lock())
                            {
                                for (t, _) in &named {
                                    top.insert(t.key.clone(), 0.0);
                                    live.remove(&t.key);
                                }
                            }
                            let _ = ack.send(Ok(()));
                            // After the answer, so playback does not wait for it: what comes in
                            // meanwhile is in the ring, and is written right behind this.
                            if let (Some(w), Some(b)) = (writer.as_mut(), before.as_mut()) {
                                if let Err(e) = w.push_before(b) {
                                    result = Err(format!("Could not write the recording: {e}"));
                                    break;
                                }
                                b.clear();
                            }
                        }
                        Err(e) => {
                            let _ =
                                ack.send(Err(format!("Could not create the recording file: {e}")));
                        }
                    }
                }
                Cmd::End { reply } => {
                    // The last of it that cannot be written does not cost the rest.
                    let _ = drain(
                        &mut consumer,
                        &mut writer,
                        &mut before,
                        &mut tap,
                        &mut monitor,
                    );
                    let r = writer.take().map_or(Ok(Vec::new()), TakeWriter::finish);
                    let _ = reply.send(r);
                }
                Cmd::Chains(c) => chains = Some(c),
            }
        }
        if let (Some(c), Some((m, _))) = (&chains, &monitor) {
            if m.follow(c.clone()) {
                chains = None;
            }
        }
        if result.is_err() {
            break;
        }
        if !loopback {
            let gone = broken.load(Ordering::SeqCst) || heard.elapsed() > STALLED;
            if gone && !lost {
                lost = true;
                shared.set_lost(&called, writer.is_some());
            }
            if lost && looked.elapsed() > RETRY {
                looked = Instant::now();
                let again = find_again(device.as_deref(), input_name.as_deref(), &config, format);
                if let Some(dev) = again {
                    // The old stream goes first: some drivers open an input only once.
                    let _ = drain(
                        &mut consumer,
                        &mut writer,
                        &mut before,
                        &mut tap,
                        &mut monitor,
                    );
                    drop(stream.take());
                    broken.store(false, Ordering::SeqCst);
                    if let Ok((s, c)) = open_input(&dev, config, format, &shared, &broken) {
                        stream = Some(s);
                        consumer = c;
                    }
                }
            }
            if consumer.slots() > 0 {
                heard = Instant::now();
                if lost {
                    lost = false;
                    // There is a hole in it.
                    if let Some(b) = before.as_mut() {
                        b.clear();
                    }
                    shared.set_lost(&called, false);
                    // What was missed is silence, so the take stays in step with the others.
                    let elapsed = (started.elapsed().as_secs_f64() * f64::from(rate)) as u64;
                    let pad = silence_to_add(elapsed, got, rate);
                    match pad_take(writer.as_mut(), &mut quiet, pad, channels) {
                        Ok(()) if writer.is_some() => {
                            got += pad;
                            if clock.get() {
                                shared.frames.fetch_add(pad, Ordering::Relaxed);
                            }
                            if let Ok(mut live) = shared.live.lock() {
                                tap.push(&quiet, &mut live);
                            }
                        }
                        Ok(()) => {}
                        Err(e) => {
                            result = Err(e);
                            break;
                        }
                    }
                }
            }
        }
        match drain(
            &mut consumer,
            &mut writer,
            &mut before,
            &mut tap,
            &mut monitor,
        ) {
            Ok(n) => {
                got += n;
                if n > 0 {
                    came = Instant::now();
                    padded = 0;
                }
            }
            Err(e) => {
                result = Err(e);
                break;
            }
        }
        if loopback && writer.is_some() {
            let elapsed = (started.elapsed().as_secs_f64() * f64::from(rate)) as u64;
            let pad = silence_to_add(elapsed, got, rate);
            if pad > 0 {
                if let Err(e) = pad_take(writer.as_mut(), &mut quiet, pad, channels) {
                    result = Err(e);
                    break;
                }
                if clock.get() {
                    shared.frames.fetch_add(pad, Ordering::Relaxed);
                }
                if let Ok(mut live) = shared.live.lock() {
                    tap.push(&quiet, &mut live);
                }
                got += pad;
            }
        }
        if let Some(b) = before.as_mut() {
            if writer.is_some() {
                b.clear();
            } else if loopback {
                // System audio sends nothing while nothing plays: that is silence, not no time.
                let quiet_for = (came.elapsed().as_secs_f64() * f64::from(rate)) as u64;
                let pad = silence_to_add(quiet_for, padded, rate);
                if pad > 0 {
                    pad_take(None, &mut quiet, pad, channels)?;
                    b.push(&quiet);
                    padded += pad;
                }
            }
            if let Ok(mut kept) = shared.kept.lock() {
                let have = b.frames();
                for (k, most) in &b.wants {
                    let secs = have.min(*most) as f32 / rate.max(1) as f32;
                    kept.insert(k.clone(), secs);
                }
            }
        }
        // Hearing yourself wants the shortest wait.
        let wait = if monitor.is_some() { 2 } else { 10 };
        thread::sleep(Duration::from_millis(wait));
    }
    drop(stream);
    if result.is_ok() {
        result = drain(
            &mut consumer,
            &mut writer,
            &mut before,
            &mut tap,
            &mut monitor,
        );
    }
    drop(monitor);
    if let (Err(e), true, Ok(mut broke)) = (&result, writer.is_some(), shared.broke.lock()) {
        *broke = Some(format!(
            "The recording stopped, because its file could not be written. Press Stop to keep what was recorded until then. ({e})"
        ));
    }
    let takes = writer.map_or(Ok(Vec::new()), TakeWriter::finish);
    match (result, takes) {
        // What was recorded until it went wrong is kept.
        (_, Ok(takes)) if !takes.is_empty() => Ok(takes),
        (Err(e), _) => Err(e),
        (Ok(_), takes) => takes,
    }
}

/// Opens the default output at the input's rate for monitoring. Returns
/// the ring that feeds it (stereo frames) and the running stream.
pub(super) fn open_monitor(
    rate: u32,
    input_name: Option<&str>,
) -> Result<(Producer<f32>, cpal::Stream), String> {
    let host = crate::engine::host::host();
    // With ASIO, the output of the driver the input is on; the output picked
    // in Settings may belong to another driver, which cannot be opened too.
    let same_driver = if crate::engine::host::asio() {
        input_name.and_then(|n| {
            host.output_devices()
                .ok()?
                .find(|d| d.description().ok().is_some_and(|x| x.name() == n))
        })
    } else {
        None
    };
    let dev = same_driver
        .or_else(|| super::output::output_device(&host))
        .ok_or("Input monitoring needs an output: no speakers or headphones found.")?;
    let mut best: Option<cpal::SupportedStreamConfig> = None;
    for c in dev.supported_output_configs().map_err(|e| e.to_string())? {
        if c.min_sample_rate() > rate || c.max_sample_rate() < rate {
            continue;
        }
        let score = |c: &cpal::SupportedStreamConfigRange| {
            (c.channels() >= 2, c.sample_format() == SampleFormat::F32)
        };
        let better = best.as_ref().is_none_or(|b| {
            let bb = (b.channels() >= 2, b.sample_format() == SampleFormat::F32);
            score(&c) > bb
        });
        if better {
            best = Some(c.with_sample_rate(rate));
        }
    }
    let supported = best.ok_or_else(|| {
        format!("Input monitoring is off: the output does not play at {rate} Hz, the input's rate. Set both to the same rate in the system sound settings.")
    })?;
    let format = supported.sample_format();
    let config: StreamConfig =
        super::host::with_buffer(supported.config(), supported.buffer_size());
    // A second of room; the writer keeps it far emptier than that.
    let (producer, consumer) = RingBuffer::<f32>::new((rate as usize * 2).max(8192));
    let stream = match format {
        SampleFormat::F32 => build_out::<f32>(&dev, config, consumer),
        SampleFormat::I16 => build_out::<i16>(&dev, config, consumer),
        SampleFormat::I24 => build_out::<cpal::I24>(&dev, config, consumer),
        SampleFormat::I32 => build_out::<i32>(&dev, config, consumer),
        SampleFormat::U16 => build_out::<u16>(&dev, config, consumer),
        other => Err(format!("Unsupported output sample format: {other}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((producer, stream))
}

fn build_out<T>(
    device: &cpal::Device,
    config: StreamConfig,
    mut consumer: Consumer<f32>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let out_channels = usize::from(config.channels).max(1);
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _| {
                // Audio thread: copy only. Silence when the ring runs dry.
                for frame in data.chunks_mut(out_channels) {
                    let (l, r) = if consumer.slots() >= 2 {
                        (consumer.pop().unwrap_or(0.0), consumer.pop().unwrap_or(0.0))
                    } else {
                        (0.0, 0.0)
                    };
                    for (i, s) in frame.iter_mut().enumerate() {
                        let v = match (out_channels, i) {
                            (1, _) => (l + r) * 0.5,
                            (_, 0) => l,
                            (_, 1) => r,
                            _ => 0.0,
                        };
                        *s = T::from_sample(v);
                    }
                }
            },
            |e| eprintln!("monitor stream error: {e}"),
            None,
        )
        .map_err(|e| e.to_string())
}

/// Opens the input: its stream, and the ring its samples arrive in.
fn open_input(
    dev: &cpal::Device,
    config: StreamConfig,
    format: SampleFormat,
    shared: &Arc<Shared>,
    broken: &Arc<AtomicBool>,
) -> Result<(cpal::Stream, Consumer<f32>), String> {
    // Two seconds of headroom between the device and the disk.
    let room = config.sample_rate as usize * usize::from(config.channels) * 2;
    let (producer, consumer) = RingBuffer::<f32>::new(room.max(8192));
    let (s, b) = (shared.clone(), broken.clone());
    let stream = match format {
        SampleFormat::F32 => build::<f32>(dev, config, producer, s, b),
        SampleFormat::I16 => build::<i16>(dev, config, producer, s, b),
        SampleFormat::I24 => build::<cpal::I24>(dev, config, producer, s, b),
        SampleFormat::I32 => build::<i32>(dev, config, producer, s, b),
        SampleFormat::U16 => build::<u16>(dev, config, producer, s, b),
        other => Err(format!("Unsupported input sample format: {other}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, consumer))
}

/// Whether a stream error means that no more sound will come.
fn gone(kind: cpal::ErrorKind) -> bool {
    matches!(
        kind,
        cpal::ErrorKind::DeviceNotAvailable | cpal::ErrorKind::StreamInvalidated
    )
}

/// Looks for an input that went away. Only the same input with the same format can go on with the
/// take, so the default input that Windows picks in its place is not taken for it.
fn find_again(
    name: Option<&str>,
    was: Option<&str>,
    config: &StreamConfig,
    format: SampleFormat,
) -> Option<cpal::Device> {
    let (dev, _) = find_device(name.or(was)).ok()?;
    let now = dev.default_input_config().ok()?;
    let same = now.sample_format() == format
        && now.sample_rate() == config.sample_rate
        && now.channels() == config.channels;
    same.then_some(dev)
}

fn build<T>(
    device: &cpal::Device,
    config: StreamConfig,
    mut producer: Producer<f32>,
    shared: Arc<Shared>,
    broken: Arc<AtomicBool>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                // Audio thread: copy only. No allocation, no locks, no disk.
                let mut peak = 0f32;
                for &s in data {
                    let v: f32 = s.to_sample();
                    peak = peak.max(v.abs());
                    if producer.push(v).is_err() {
                        shared.overruns.fetch_add(1, Ordering::Relaxed);
                        break;
                    }
                }
                shared.peak.fetch_max(peak.to_bits(), Ordering::Relaxed);
            },
            move |e| {
                eprintln!("record stream error: {e}");
                // A late buffer is no reason to think the device is gone: the stream goes on.
                if gone(e.kind()) {
                    broken.store(true, Ordering::SeqCst);
                }
            },
            None,
        )
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_take_cut_short_still_opens() {
        let dir = tempfile::tempdir().unwrap();
        let mk = |key: &str| RecordTarget {
            key: key.into(),
            input: None,
            channels: 1,
            name: key.into(),
            monitor: false,
            chain: None,
            keep_secs: 0.0,
        };
        let targets = [(mk("a"), vec![0]), (mk("b"), vec![0, 1])];
        let mut w = TakeWriter::create(dir.path(), &targets, 8_000, 2).unwrap();
        for _ in 0..25 {
            w.push(&[0.25; 2_000]).unwrap();
        }
        let paths: Vec<_> = w.takes.iter().map(|t| t.0.path.clone()).collect();
        // The program ends here without closing the files.
        std::mem::forget(w);
        for path in &paths {
            let left = hound::WavReader::open(path).unwrap().duration();
            assert!((24_000..=25_000).contains(&left), "{left}");
        }
        // A header that never got its lengths, and half a frame at the end.
        for (path, channels) in paths.iter().zip([1u16, 2]) {
            let mut raw = std::fs::read(path).unwrap();
            let at = raw.windows(4).position(|w| w == b"data").unwrap();
            raw[4..8].fill(0);
            raw[at + 4..at + 8].fill(0);
            let frame = 4 * usize::from(channels);
            raw.truncate(at + 8 + 20_000 * frame + 3);
            std::fs::write(path, raw).unwrap();
            assert_eq!(mend(path, channels), Ok(20_000));
            let mut read = hound::WavReader::open(path).unwrap();
            assert_eq!(read.duration(), 20_000);
            assert!(read.samples::<f32>().all(|v| v.unwrap() == 0.25));
        }
    }

    #[test]
    fn open_inputs_are_reused_only_for_the_same_setup() {
        let mk = |name: &str, monitor: bool| -> Vec<DeviceGroup> {
            let t = RecordTarget {
                key: "a".into(),
                input: None,
                channels: 1,
                name: name.into(),
                monitor,
                chain: None,
                keep_secs: 0.0,
            };
            vec![(None, vec![(t, vec![0])])]
        };
        // A new file name does not change what the streams were opened for.
        assert_eq!(
            signature(&mk("Take 1", true)),
            signature(&mk("Take 2", true))
        );
        // Turning monitoring on or off does.
        assert_ne!(
            signature(&mk("Take 1", true)),
            signature(&mk("Take 1", false))
        );
    }

    #[test]
    fn routes_follow_the_track_input() {
        assert_eq!(
            route(None, 1),
            Some(Route {
                device: None,
                channels: vec![0]
            })
        );
        assert_eq!(
            route(None, 2),
            Some(Route {
                device: None,
                channels: vec![0, 1]
            })
        );
        assert_eq!(route(Some("none"), 2), None);
        assert_eq!(
            route(Some("Mono: Yeti Stereo Microphone 2"), 1),
            Some(Route {
                device: Some("Yeti Stereo Microphone".into()),
                channels: vec![1]
            })
        );
        assert_eq!(
            route(Some("Stereo: Scarlett 2i2 USB 1-2"), 2),
            Some(Route {
                device: Some("Scarlett 2i2 USB".into()),
                channels: vec![0, 1]
            })
        );
        // Garbage falls back to the default input.
        assert_eq!(
            route(Some("Mono: nothing"), 1),
            Some(Route {
                device: None,
                channels: vec![0]
            })
        );
    }

    #[test]
    fn live_tap_measures_each_target() {
        let mk = |key: &str| RecordTarget {
            key: key.into(),
            input: None,
            channels: 1,
            name: key.into(),
            monitor: false,
            chain: None,
            keep_secs: 0.0,
        };
        let mut tap = LiveTap::new(&[(mk("a"), vec![0]), (mk("b"), vec![1])], 2);
        let mut live = HashMap::new();
        let mut frames = Vec::new();
        for i in 0..LIVE_BLOCK + 10 {
            frames.extend_from_slice(&[if i == 5 { 0.8 } else { 0.1 }, -0.25]);
        }
        tap.push(&frames, &mut live);
        assert!((live["a"].peak - 0.8).abs() < 1e-6);
        // One block of 32 frames per channel (min, max), as the peak cache would store it.
        assert_eq!(live["a"].channels, 1);
        assert_eq!(live["a"].blocks, vec![3277, 26214]);
        assert_eq!(live["b"].blocks, vec![-8192, -8192]);
    }

    #[test]
    fn writer_splits_device_channels_into_takes() {
        let dir = tempfile::tempdir().unwrap();
        let mk = |key: &str| RecordTarget {
            key: key.into(),
            input: None,
            channels: 1,
            name: key.into(),
            monitor: false,
            chain: None,
            keep_secs: 0.0,
        };
        let mut w = TakeWriter::create(
            dir.path(),
            &[
                (mk("left"), vec![0]),
                (mk("right"), vec![1]),
                (mk("both"), vec![0, 1]),
                (mk("missing"), vec![5]),
            ],
            48_000,
            2,
        )
        .unwrap();
        // Three stereo frames: (0.1, -0.1), (0.2, -0.2), (0.3, -0.3).
        w.push(&[0.1, -0.1, 0.2, -0.2, 0.3, -0.3]).unwrap();
        let takes = w.finish().unwrap();
        assert_eq!(takes.len(), 4);
        assert!(takes
            .iter()
            .all(|t| t.length == 3 && t.sample_rate == 48_000));
        let read = |t: &Take| -> Vec<f32> {
            hound::WavReader::open(&t.path)
                .unwrap()
                .samples::<f32>()
                .map(|s| s.unwrap())
                .collect()
        };
        assert_eq!(read(&takes[0]), vec![0.1, 0.2, 0.3]);
        assert_eq!(read(&takes[1]), vec![-0.1, -0.2, -0.3]);
        assert_eq!(read(&takes[2]), vec![0.1, -0.1, 0.2, -0.2, 0.3, -0.3]);
        assert_eq!(read(&takes[3]), vec![0.0, 0.0, 0.0]);
        assert_eq!(takes[2].channels, 2);
    }

    #[test]
    fn a_lost_input_is_named_and_what_to_do_is_said() {
        assert!(lost_note(&[]).is_none());
        let one = lost_note(&["USB Mic".into()]).unwrap();
        assert!(
            one.starts_with("\"USB Mic\" stopped sending sound."),
            "{one}"
        );
        assert!(lost_note(&["a".into(), "b".into()])
            .unwrap()
            .starts_with("2 inputs"));
    }

    #[test]
    fn pads_system_audio_only_when_well_behind() {
        assert_eq!(silence_to_add(48_000, 48_000, 48_000), 0);
        assert_eq!(
            silence_to_add(52_000, 48_000, 48_000),
            0,
            "under 100 ms behind"
        );
        assert_eq!(silence_to_add(96_000, 48_000, 48_000), 48_000 - 2_400);
        assert_eq!(silence_to_add(0, 10, 48_000), 0);
    }

    fn asks(key: &str, keep_secs: f32) -> RecordTarget {
        RecordTarget {
            key: key.into(),
            input: None,
            channels: 1,
            name: key.into(),
            monitor: false,
            chain: None,
            keep_secs,
        }
    }

    fn read(t: &Take) -> Vec<f32> {
        let r = hound::WavReader::open(&t.path).unwrap();
        r.into_samples::<f32>().map(|s| s.unwrap()).collect()
    }

    /// Frames `from..to` of two channels that count up, the second below zero.
    fn count(from: usize, to: usize) -> Vec<f32> {
        (from..to).flat_map(|i| [i as f32, -(i as f32)]).collect()
    }

    #[test]
    fn a_take_begins_with_what_was_kept_and_nothing_is_lost_or_doubled() {
        // At ten frames a second: one keeps two seconds, one half a second, one nothing.
        let targets = [
            (asks("a", 2.0), vec![0]),
            (asks("b", 0.5), vec![1, 0]),
            (asks("c", 0.0), vec![1]),
        ];
        let mut b = Before::new(&targets, 10, 2).unwrap();
        for i in 0..7 {
            b.push(&count(i * 5, i * 5 + 5));
        }
        assert_eq!(b.frames(), 20);
        let dir = tempfile::tempdir().unwrap();
        let mut w = TakeWriter::create(dir.path(), &targets, 10, 2).unwrap();
        w.push_before(&b).unwrap();
        w.push(&count(35, 38)).unwrap();
        let takes = w.finish().unwrap();
        assert_eq!((takes[0].lead, takes[0].length), (20, 23));
        let want: Vec<f32> = (15..38).map(|i| i as f32).collect();
        assert_eq!(read(&takes[0]), want);
        assert_eq!((takes[1].lead, takes[1].length), (5, 8));
        let want: Vec<f32> = (30..38).flat_map(|i| [-(i as f32), i as f32]).collect();
        assert_eq!(read(&takes[1]), want);
        assert_eq!((takes[2].lead, takes[2].length), (0, 3));
        assert_eq!(read(&takes[2]), vec![-35.0, -36.0, -37.0]);
    }

    #[test]
    fn what_was_kept_can_be_short_of_what_was_asked() {
        let targets = [(asks("a", 30.0), vec![0]), (asks("gone", 30.0), vec![7])];
        let mut b = Before::new(&targets, 10, 2).unwrap();
        b.push(&count(1, 4));
        let dir = tempfile::tempdir().unwrap();
        let mut w = TakeWriter::create(dir.path(), &targets, 10, 2).unwrap();
        w.push_before(&b).unwrap();
        let takes = w.finish().unwrap();
        assert_eq!((takes[0].lead, read(&takes[0])), (3, vec![1.0, 2.0, 3.0]));
        // An input the device does not have stays silent, and as long as the others.
        assert_eq!((takes[1].lead, read(&takes[1])), (3, vec![0.0; 3]));
    }

    #[test]
    fn nothing_is_kept_unless_it_is_asked_for() {
        for secs in [0.0, -1.0, f32::NAN] {
            assert!(Before::new(&[(asks("a", secs), vec![0])], 48_000, 2).is_none());
        }
        // Never more than the most there is.
        let b = Before::new(&[(asks("a", 9000.0), vec![0])], 48_000, 2).unwrap();
        assert_eq!(b.most, 48_000 * 30);
        // Only the channels asked for take room.
        let mut b = Before::new(&[(asks("a", 1.0), vec![6])], 10, 8).unwrap();
        b.push(&[0.0; 80]);
        assert_eq!((b.frames(), b.kept.len()), (10, 10));
    }

    #[test]
    fn recording_some_of_the_open_inputs_keeps_them_open() {
        let g = |keys: &[&str]| -> Vec<DeviceGroup> {
            let t = keys.iter().map(|k| (asks(k, 10.0), vec![0])).collect();
            vec![(None, t)]
        };
        let open = signature(&g(&["0", "1", "2"]));
        assert!(signature(&g(&["1"])).iter().all(|s| open.contains(s)));
        assert!(!signature(&g(&["3"])).iter().all(|s| open.contains(s)));
    }
}
