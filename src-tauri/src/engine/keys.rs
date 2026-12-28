// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Playing and recording a MIDI keyboard. While a MIDI track is armed, its instrument is heard
//! live, through the track's Voice Chain, on a sound output of its own; while the session records,
//! what is played is kept with the place of each key. The instrument heard live is a second copy,
//! apart from the one that plays the track's clips.
//!
//! The keyboard, the interface and playback each reach this from their own thread, so it is one
//! place for the whole app, as the plug-ins are.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use altered_plughost::protocol::NoteEvent;

use super::monitor;
use crate::controllers::{Kind, Message};
use crate::dsp::effects::ChainProcessor;
use crate::midi_take::{self, Clock, Key, Pedal, Played};
use crate::plugins::instance::{self, Instrument};
use crate::session::model::{EffectChain, EffectSlot, Id, Tempo, Track, TrackKind};

/// The sustain pedal's controller number.
const PEDAL: u8 = 64;

/// Frames made at a time.
const BLOCK: usize = 128;

/// An armed MIDI track.
#[derive(Debug, Clone, PartialEq)]
pub struct Armed {
    pub key: String,
    /// The keyboard it listens to; None is all of them.
    pub port: Option<String>,
    pub instrument: Option<EffectSlot>,
    pub chain: EffectChain,
}

/// The armed MIDI tracks among `tracks`, under the keys that `key` gives them by place and id.
pub fn armed_of(tracks: &[Track], key: impl Fn(usize, Id) -> String) -> Vec<Armed> {
    tracks
        .iter()
        .enumerate()
        .filter(|(_, t)| t.kind == TrackKind::Midi && t.record_armed)
        .map(|(i, t)| Armed {
            key: key(i, t.id),
            port: t.input.clone().filter(|p| !p.is_empty()),
            instrument: t.instrument.clone(),
            chain: t.effects.clone(),
        })
        .collect()
}

/// The keyboards those tracks need: None for every one that is connected.
pub fn ports(tracks: &[Armed]) -> Option<Vec<String>> {
    tracks.iter().map(|t| t.port.clone()).collect()
}

struct Taken {
    /// The port, when, and the key.
    keys: Vec<(String, f64, Key)>,
    clock: Clock,
    began: Instant,
}

#[derive(Default)]
struct State {
    tracks: Vec<Armed>,
    tempo: Option<Tempo>,
    /// Keys and pads that do something else, as (channel, number).
    bound: HashSet<(u8, u8)>,
    pedals: HashMap<(String, u8), Pedal>,
    live: Option<Sender<Msg>>,
    take: Option<Taken>,
    note: Option<String>,
}

fn state() -> MutexGuard<'static, State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// Takes the armed MIDI tracks as they are now, and starts or ends the sound for them. `bound` is
/// the notes that the controller's list gives something else to do.
pub fn follow(tracks: Vec<Armed>, tempo: Tempo, bound: HashSet<(u8, u8)>) {
    let mut s = state();
    s.bound = bound;
    if s.tracks == tracks && s.tempo.as_ref() == Some(&tempo) {
        return;
    }
    s.tracks = tracks.clone();
    s.tempo = Some(tempo.clone());
    let heard: Vec<Armed> = tracks
        .into_iter()
        .filter(|t| t.instrument.is_some())
        .collect();
    if heard.is_empty() {
        // Dropping the way to it ends the thread.
        s.live = None;
        return;
    }
    let ask = Msg::Tracks(heard, tempo);
    let ask = match &s.live {
        Some(l) => match l.send(ask) {
            Ok(()) => return,
            Err(gone) => gone.0,
        },
        None => ask,
    };
    let (tx, rx) = mpsc::channel();
    let _ = tx.send(ask);
    let thread = thread::Builder::new().name("keys".into());
    s.live = thread.spawn(move || play_live(&rx)).is_ok().then_some(tx);
}

/// A message from a keyboard, on the MIDI driver's thread.
pub fn heard(m: &Message) {
    let now = Instant::now();
    let mut s = state();
    if s.tracks.is_empty() {
        return;
    }
    let bound = m.kind == Kind::Note && s.bound.contains(&(m.channel, m.number));
    let value = m.value.min(127) as u8;
    let pedal = s.pedals.entry((m.port.clone(), m.channel)).or_default();
    let keys = match m.kind {
        Kind::Note if !bound => pedal.key(Key {
            on: value > 0,
            pitch: m.number,
            velocity: value,
        }),
        Kind::Cc if m.number == PEDAL => pedal.pedal(value >= 64),
        _ => return,
    };
    for k in keys {
        if let Some(l) = &s.live {
            let _ = l.send(Msg::Key(m.port.clone(), k));
        }
        if let Some(t) = &mut s.take {
            let at = now.saturating_duration_since(t.began).as_secs_f64();
            t.keys.push((m.port.clone(), at, k));
        }
    }
}

/// The playhead is at `position` seconds now. Told by playback each time it is asked.
pub fn clock(position: f64) {
    if let Some(t) = &mut state().take {
        let now = t.began.elapsed().as_secs_f64();
        t.clock.tell(now, position);
    }
}

/// Recording begins: what is played is kept. True when a MIDI track is armed.
pub fn begin() -> bool {
    let mut s = state();
    s.take = (!s.tracks.is_empty()).then(|| Taken {
        keys: Vec::new(),
        clock: Clock::default(),
        began: Instant::now(),
    });
    s.take.is_some()
}

/// Recording ended: what each armed track heard, under its key.
pub fn finish() -> Vec<(String, Vec<Played>)> {
    let mut s = state();
    let Some(t) = s.take.take() else {
        return Vec::new();
    };
    let Some(end) = t.clock.at(t.began.elapsed().as_secs_f64()) else {
        return Vec::new();
    };
    s.tracks
        .iter()
        .map(|track| {
            // Two keyboards at once: each key ends its own note.
            let mut by_port: HashMap<&str, Vec<(f64, Key)>> = HashMap::new();
            for (port, at, k) in &t.keys {
                if track.port.as_ref().is_none_or(|p| p == port) {
                    let at = t.clock.at(*at).unwrap_or(0.0);
                    by_port.entry(port).or_default().push((at, *k));
                }
            }
            let mut all: Vec<Played> = by_port
                .values()
                .flat_map(|keys| midi_take::notes(keys, end))
                .collect();
            all.sort_by(|a, b| a.from.total_cmp(&b.from));
            (track.key.clone(), all)
        })
        .collect()
}

/// Why the keyboard is not heard, once.
pub fn take_note() -> Option<String> {
    state().note.take()
}

enum Msg {
    Tracks(Vec<Armed>, Tempo),
    Key(String, Key),
}

struct Voice {
    armed: Armed,
    instrument: Instrument,
    chain: Option<ChainProcessor>,
    events: Vec<NoteEvent>,
    down: HashSet<u8>,
}

/// The armed tracks' instruments, played as the keys come.
pub struct Voices {
    all: Vec<Voice>,
    rate: u32,
    side: Vec<f32>,
    copies: HashSet<Id>,
}

impl Voices {
    pub fn new(rate: u32) -> Self {
        Self {
            all: Vec::new(),
            rate,
            side: Vec::new(),
            copies: HashSet::new(),
        }
    }

    /// Starts the instruments of `tracks`, keeping those that did not change. The notes to show.
    pub fn follow(&mut self, tracks: Vec<Armed>, tempo: &Tempo) -> Vec<String> {
        let mut was = std::mem::take(&mut self.all);
        let mut said = Vec::new();
        for armed in tracks {
            let Some(slot) = armed.instrument.clone() else {
                continue;
            };
            if let Some(i) = was.iter().position(|v| v.armed == armed) {
                self.all.push(was.swap_remove(i));
                continue;
            }
            // Only the instrument's controls moved: it goes on playing.
            let only_moved = |v: &Voice| {
                let mut a = v.armed.clone();
                if let Some(i) = &mut a.instrument {
                    i.params.clone_from(&slot.params);
                }
                a == armed
            };
            if let Some(i) = was.iter().position(only_moved) {
                let mut v = was.swap_remove(i);
                v.instrument.follow(&slot);
                v.armed = armed;
                self.all.push(v);
                continue;
            }
            let mut slot = slot;
            slot.id = instance::monitor_id(slot.id);
            self.copies.insert(slot.id);
            let instrument = instance::monitoring(|| Instrument::start(&slot, self.rate, tempo));
            let chain = monitor::heard(&armed.chain);
            self.copies.extend(chain.slots.iter().map(|s| s.id));
            let (chain, _, why) = monitor::load(&chain, self.rate);
            said.extend(why);
            self.all.push(Voice {
                armed,
                instrument,
                chain,
                events: Vec::new(),
                down: HashSet::new(),
            });
        }
        said
    }

    pub fn key(&mut self, port: &str, k: Key) {
        for v in &mut self.all {
            // A key let go always reaches the track that heard it pressed.
            let mine = v.armed.port.as_ref().is_none_or(|p| p == port);
            let on = k.on && mine;
            if !on && !v.down.remove(&k.pitch) {
                continue;
            }
            if on {
                v.down.insert(k.pitch);
            }
            v.events.push(NoteEvent {
                offset: 0,
                on,
                pitch: k.pitch,
                velocity: f32::from(k.velocity) / 127.0,
            });
        }
    }

    /// The next stereo block, added up, into `out`.
    pub fn render(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        self.side.resize(out.len(), 0.0);
        for v in &mut self.all {
            v.instrument.play(&v.events, &mut self.side);
            v.events.clear();
            if let Some(c) = &mut v.chain {
                c.process(&mut self.side);
            }
            for (o, s) in out.iter_mut().zip(&self.side) {
                *o += *s;
            }
        }
        out.iter_mut().for_each(|v| *v = v.clamp(-1.0, 1.0));
    }

    fn quiet(&self) -> bool {
        self.all
            .iter()
            .all(|v| v.down.is_empty() && v.events.is_empty())
    }
}

impl Drop for Voices {
    fn drop(&mut self) {
        self.all.clear();
        instance::release(&self.copies);
    }
}

fn play_live(rx: &Receiver<Msg>) {
    let rate = super::output::device_rate();
    let mut voices = Voices::new(rate);
    let mut speaker = None;
    let mut block = [0.0f32; BLOCK * 2];
    // How much sound waits for the speakers: little, and more when the device takes larger bites.
    let mut depth = rate as usize / 80;
    let most = rate as usize / 10;
    let mut silent = 0usize;
    let mut filled = false;
    loop {
        // With no key down and nothing ringing, it only waits.
        let resting = speaker.is_none() || silent > rate as usize * 2;
        let mut next = if resting {
            filled = false;
            match rx.recv_timeout(Duration::from_millis(500)) {
                Ok(m) => Some(m),
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        } else {
            match rx.try_recv() {
                Ok(m) => Some(m),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => return,
            }
        };
        while let Some(m) = next.take() {
            silent = 0;
            match m {
                Msg::Key(port, k) => voices.key(&port, k),
                Msg::Tracks(tracks, tempo) => {
                    let mut said = voices.follow(tracks, &tempo);
                    if speaker.is_none() {
                        match super::record::open_monitor(rate, None) {
                            Ok(s) => speaker = Some(s),
                            Err(e) => said.push(e),
                        }
                    }
                    if !said.is_empty() {
                        state().note = Some(said.join(" "));
                    }
                    // Loading took a while: keys pressed meanwhile are heard, the gap is not.
                    filled = false;
                }
            }
            next = rx.try_recv().ok();
        }
        let Some((out, _)) = &mut speaker else {
            continue;
        };
        let waiting = (out.buffer().capacity() - out.slots()) / 2;
        if waiting == 0 && filled {
            // It ran dry: this device needs more ahead.
            depth = (depth * 3 / 2).min(most);
        }
        if waiting >= depth {
            filled = true;
            thread::sleep(Duration::from_millis(1));
            continue;
        }
        voices.render(&mut block);
        let sounds = block.iter().any(|v| v.abs() > 1e-5);
        silent = if sounds || !voices.quiet() {
            0
        } else {
            silent + BLOCK
        };
        for v in block {
            let _ = out.push(v);
        }
    }
}
