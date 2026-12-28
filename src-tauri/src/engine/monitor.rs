// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Hearing yourself while recording: the monitored inputs, each through its track's Voice Chain,
//! mixed to stereo for the speakers.
//!
//! It runs on a thread of its own, so a slow or hung effect can never hold up the recording. The
//! built-in effects sound at once. Plug-ins join when they have loaded: each is a second copy,
//! apart from the one playback uses, so the two never hear each other's sound. A plug-in that looks
//! ahead too far is left out, since that delay would be heard. A change to the chain is heard while
//! monitoring goes on.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::sync::Arc;
use std::thread;

use rtrb::Producer;

use super::record::RecordTarget;
use crate::dsp::effects::ChainProcessor;
use crate::plugins::{self, instance};
use crate::session::model::{EffectChain, Id};

/// The longest look-ahead a monitored plug-in may have, in seconds.
const MOST_LOOK_AHEAD: f64 = 0.012;

/// Most monitor audio allowed to wait for the speakers, in seconds. More
/// than this and new audio is dropped, so the delay cannot creep up.
const MAX_QUEUE: f64 = 0.08;

/// How many blocks of input may wait for the effects.
const MAX_BLOCKS: usize = 32;

/// The part of a chain that can be monitored: not what listens to another track, which is not
/// here, and with the plug-ins under the ids of their second copies.
pub(super) fn heard(chain: &EffectChain) -> EffectChain {
    let mut c = chain.clone();
    c.slots.retain(|s| s.sidechain.is_none());
    for s in &mut c.slots {
        if plugins::is_plugin(&s.effect) {
            s.id = instance::monitor_id(s.id);
        }
    }
    c
}

fn has_plugins(c: &EffectChain) -> bool {
    c.enabled
        && c.slots
            .iter()
            .any(|s| s.enabled && plugins::is_plugin(&s.effect))
}

/// `c` without the plug-ins that `keep` says no to.
fn only(c: &EffectChain, keep: impl Fn(Id) -> bool) -> EffectChain {
    let mut c = c.clone();
    c.slots
        .retain(|s| !plugins::is_plugin(&s.effect) || keep(s.id));
    c
}

/// What a loader brings back: which side it is for, which ask it answers, the chain, the plug-ins
/// left out, and why.
type Loaded = (usize, u64, Option<ChainProcessor>, HashSet<Id>, Vec<String>);

/// Starts a chain's plug-ins and builds it, without the ones that cannot be monitored.
pub(super) fn load(
    c: &EffectChain,
    rate: u32,
) -> (Option<ChainProcessor>, HashSet<Id>, Vec<String>) {
    let (mut out, mut why) = (HashSet::new(), Vec::new());
    let most = (MOST_LOOK_AHEAD * f64::from(rate)) as usize;
    let chain = instance::monitoring(|| {
        for s in c.slots.iter().filter(|s| s.enabled) {
            if !plugins::is_plugin(&s.effect) {
                continue;
            }
            let name = plugins::find(&s.effect).map_or("A plug-in".into(), |f| f.info.name.clone());
            let host = instance::host_for(s, rate);
            match host.and_then(|h| h.lock().ok().map(|h| h.latency())) {
                Some(ahead) if ahead > most => {
                    let ms = ahead as f64 * 1000.0 / f64::from(rate.max(1));
                    why.push(format!("{name} adds {ms:.0} ms of delay, so it is not heard while monitoring. The recording and the mix are not affected."));
                }
                Some(_) => continue,
                None => why.push(format!(
                    "{name} did not start, so it is not heard while monitoring."
                )),
            }
            out.insert(s.id);
        }
        ChainProcessor::new(&only(c, |id| !out.contains(&id)), rate)
    });
    (chain, out, why)
}

/// One monitored input.
struct Side {
    key: String,
    channels: Vec<usize>,
    /// What it should sound like, and what it does now.
    wanted: EffectChain,
    chain: Option<ChainProcessor>,
    /// Plug-ins that cannot be heard.
    without: HashSet<Id>,
    /// Its plug-ins are on their way.
    loading: bool,
    ask: u64,
}

/// Mixes the monitored targets' channels to stereo for the speakers. A
/// mono target goes to both sides; a stereo one keeps its sides.
pub struct MonitorMix {
    sides: Vec<Side>,
    rate: u32,
    device_channels: usize,
    side: Vec<f32>,
    sum: Vec<f32>,
    results: (mpsc::Sender<Loaded>, Receiver<Loaded>),
    notes: Vec<String>,
}

impl MonitorMix {
    /// None when no target asks to be monitored.
    pub fn new(
        targets: &[(RecordTarget, Vec<usize>)],
        device_channels: usize,
        rate: u32,
    ) -> Option<Self> {
        let sides: Vec<Side> = targets
            .iter()
            .filter(|(t, c)| t.monitor && !c.is_empty())
            .map(|(t, c)| Side {
                key: t.key.clone(),
                channels: c.clone(),
                wanted: t.chain.as_ref().map(heard).unwrap_or_default(),
                chain: None,
                without: HashSet::new(),
                loading: false,
                ask: 0,
            })
            .collect();
        if sides.is_empty() {
            return None;
        }
        let mut mix = Self {
            sides,
            rate,
            device_channels: device_channels.max(1),
            side: Vec::new(),
            sum: Vec::new(),
            results: mpsc::channel(),
            notes: Vec::new(),
        };
        for i in 0..mix.sides.len() {
            mix.rebuild(i);
        }
        Some(mix)
    }

    /// Builds one side's chain anew: the built-in effects now, its plug-ins when they are ready.
    fn rebuild(&mut self, i: usize) {
        let s = &mut self.sides[i];
        s.ask += 1;
        s.loading = has_plugins(&s.wanted);
        s.without.clear();
        s.chain = ChainProcessor::new(&only(&s.wanted, |_| false), self.rate);
        if !s.loading {
            return;
        }
        let (ask, wanted, rate) = (s.ask, s.wanted.clone(), self.rate);
        let back = self.results.0.clone();
        let _ = thread::Builder::new()
            .name("monitor-load".into())
            .spawn(move || {
                let (chain, out, why) = load(&wanted, rate);
                let _ = back.send((i, ask, chain, out, why));
            });
    }

    /// Takes the tracks' chains as they are now. Moved controls are heard at once; anything else
    /// builds the chain again.
    pub fn follow(&mut self, chains: &HashMap<String, EffectChain>) {
        for i in 0..self.sides.len() {
            let s = &mut self.sides[i];
            let Some(now) = chains.get(&s.key).map(heard) else {
                continue;
            };
            if now == s.wanted {
                continue;
            }
            s.wanted = now;
            // While its plug-ins load, the change waits for them.
            if !s.loading {
                self.fit(i);
            }
        }
    }

    /// Brings a side's running chain to what is wanted.
    fn fit(&mut self, i: usize) {
        let s = &mut self.sides[i];
        let part = only(&s.wanted, |id| !s.without.contains(&id));
        if s.chain.as_mut().is_some_and(|c| c.follow(&part)) {
            return;
        }
        if has_plugins(&part) {
            self.rebuild(i);
        } else {
            // No plug-in to start: those left out stay out.
            s.chain = ChainProcessor::new(&part, self.rate);
        }
    }

    /// Puts in the chains whose plug-ins have loaded.
    fn arrivals(&mut self) {
        while let Ok((i, ask, chain, out, why)) = self.results.1.try_recv() {
            let s = &mut self.sides[i];
            if s.ask == ask {
                s.chain = chain;
                s.without = out;
                s.loading = false;
                self.notes.extend(why);
                self.fit(i);
            }
        }
    }

    /// Why something is not heard, since the last time this was asked.
    pub fn take_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }

    /// Appends one stereo frame (left, right) per whole input frame.
    pub fn mix(&mut self, interleaved: &[f32], out: &mut Vec<f32>) {
        self.arrivals();
        let frames = interleaved.len() / self.device_channels;
        self.sum.clear();
        self.sum.resize(frames * 2, 0.0);
        for s in &mut self.sides {
            self.side.clear();
            for frame in interleaved.chunks_exact(self.device_channels) {
                let at = |i: usize| {
                    s.channels
                        .get(i)
                        .and_then(|&c| frame.get(c))
                        .copied()
                        .unwrap_or(0.0)
                };
                self.side.push(at(0));
                self.side.push(at(usize::from(s.channels.len() > 1)));
            }
            if let Some(c) = &mut s.chain {
                c.process(&mut self.side);
            }
            for (s, v) in self.sum.iter_mut().zip(&self.side) {
                *s += *v;
            }
        }
        out.extend(self.sum.iter().map(|v| v.clamp(-1.0, 1.0)));
    }

    /// The second copies of plug-ins it uses.
    fn copies(&self) -> HashSet<Id> {
        self.sides
            .iter()
            .flat_map(|s| &s.wanted.slots)
            .filter(|s| plugins::is_plugin(&s.effect))
            .map(|s| s.id)
            .collect()
    }
}

enum Msg {
    Sound(Vec<f32>),
    Chains(Arc<HashMap<String, EffectChain>>),
}

/// The running monitor thread. It ends when this is dropped.
pub struct Monitor(SyncSender<Msg>);

impl Monitor {
    /// Starts it. `out` feeds the speakers; `note` is told why something is not heard.
    pub fn start(
        mix: MonitorMix,
        out: Producer<f32>,
        note: impl Fn(String) + Send + 'static,
    ) -> Option<Self> {
        let (tx, rx) = mpsc::sync_channel(MAX_BLOCKS);
        thread::Builder::new()
            .name("monitor".into())
            .spawn(move || work(mix, out, &rx, note))
            .ok()?;
        Some(Self(tx))
    }

    /// Sends a block of the device's sound. Dropped when the effects are too far behind.
    pub fn push(&self, block: &[f32]) {
        let _ = self.0.try_send(Msg::Sound(block.to_vec()));
    }

    /// The tracks' chains as they are now. False when it is too busy to take them.
    pub fn follow(&self, chains: Arc<HashMap<String, EffectChain>>) -> bool {
        !matches!(
            self.0.try_send(Msg::Chains(chains)),
            Err(mpsc::TrySendError::Full(_))
        )
    }
}

fn work(mut mix: MonitorMix, mut out: Producer<f32>, rx: &Receiver<Msg>, note: impl Fn(String)) {
    let max_queue = (MAX_QUEUE * f64::from(mix.rate)) as usize * 2;
    let mut mixed: Vec<f32> = Vec::new();
    let mut copies = mix.copies();
    loop {
        let first = match rx.recv() {
            Ok(m) => m,
            Err(_) => break,
        };
        // After a slow moment only the newest sound matters.
        let mut next = Some(first);
        let mut waiting = Vec::new();
        while let Some(m) = next.take() {
            match m {
                Msg::Sound(b) => waiting.push(b),
                Msg::Chains(c) => {
                    mix.follow(&c);
                    copies.extend(mix.copies());
                }
            }
            next = match rx.try_recv() {
                Ok(m) => Some(m),
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => None,
            };
        }
        for b in waiting {
            mixed.clear();
            mix.mix(&b, &mut mixed);
            let queued = out.buffer().capacity() - out.slots();
            if queued + mixed.len() <= max_queue.max(mixed.len()) {
                for &v in &mixed {
                    if out.push(v).is_err() {
                        break;
                    }
                }
            }
        }
        let said = mix.take_notes();
        if !said.is_empty() {
            note(said.join(" "));
        }
    }
    drop(mix);
    instance::release(&copies);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::model::{new_id, EffectSlot};

    fn target(key: &str, monitor: bool, chain: Option<EffectChain>) -> RecordTarget {
        RecordTarget {
            key: key.into(),
            input: None,
            channels: 1,
            name: key.into(),
            monitor,
            chain,
        }
    }

    fn gain(db: f64) -> EffectChain {
        let mut c = EffectChain::default();
        c.slots.push(EffectSlot {
            id: Id::from_u128(7),
            effect: "altaudio.gain".into(),
            enabled: true,
            params: [("gain".to_string(), db)].into(),
            preset: None,
            sidechain: None,
            plugin_state: None,
            data: None,
            position: None,
        });
        c
    }

    #[test]
    fn only_marked_targets_are_heard_in_stereo() {
        let mk = |k: &str, on: bool| target(k, on, None);
        assert!(MonitorMix::new(&[(mk("a", false), vec![0])], 3, 48_000).is_none());
        // Three channels: a mono mic on 0, a stereo pair on 1 and 2, and one that is not heard.
        let all = [
            (mk("a", true), vec![0]),
            (mk("b", true), vec![1, 2]),
            (mk("c", false), vec![0]),
        ];
        let mut m = MonitorMix::new(&all, 3, 48_000).unwrap();
        let mut out = Vec::new();
        m.mix(&[0.1, 0.2, 0.3, 0.9, 0.9, -0.5], &mut out);
        let want = [0.3, 0.4, 1.0, 0.4];
        assert!(
            out.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-6),
            "{out:?}"
        );
    }

    #[test]
    fn a_moved_control_is_heard_without_building_again() {
        let t = target("mic", true, Some(gain(0.0)));
        let mut m = MonitorMix::new(&[(t, vec![0])], 1, 48_000).unwrap();
        let mut out = Vec::new();
        m.mix(&[0.8], &mut out);
        assert!((out[0] - 0.8).abs() < 1e-4);
        let ask = m.sides[0].ask;
        m.follow(&HashMap::from([("mic".to_string(), gain(-6.0206))]));
        assert_eq!(m.sides[0].ask, ask, "built again");
        out.clear();
        m.mix(&[0.8], &mut out);
        assert!((out[0] - 0.4).abs() < 1e-3, "{out:?}");
        // An effect more, or one switched off, builds it again.
        let mut off = gain(-6.0206);
        off.slots[0].enabled = false;
        m.follow(&HashMap::from([("mic".to_string(), off)]));
        out.clear();
        m.mix(&[0.8], &mut out);
        assert!((out[0] - 0.8).abs() < 1e-4);
    }

    #[test]
    fn a_plug_in_that_is_not_there_says_so_and_the_rest_is_heard() {
        let mut c = gain(-6.0206);
        let mut p = c.slots[0].clone();
        p.id = new_id();
        p.effect = "vst3:00000000000000000000000000000000".into();
        c.slots.push(p);
        let t = target("mic", true, Some(c));
        let mut m = MonitorMix::new(&[(t, vec![0])], 1, 48_000).unwrap();
        let mut out = Vec::new();
        for _ in 0..200 {
            out.clear();
            m.mix(&[0.8], &mut out);
            assert!((out[0] - 0.4).abs() < 1e-3);
            if !m.sides[0].loading {
                break;
            }
            thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(m.sides[0].without.len(), 1);
        let said = m.take_notes();
        assert!(said[0].contains("did not start"), "{said:?}");
    }

    #[test]
    fn the_thread_plays_and_follows() {
        let t = target("mic", true, Some(gain(0.0)));
        let mix = MonitorMix::new(&[(t, vec![0])], 1, 48_000).unwrap();
        let (tx, mut rx) = rtrb::RingBuffer::new(4096);
        let m = Monitor::start(mix, tx, |_| {}).unwrap();
        assert!(m.follow(Arc::new(HashMap::from([(
            "mic".to_string(),
            gain(-6.0206)
        )]))));
        m.push(&[0.8; 64]);
        let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while rx.slots() < 128 && std::time::Instant::now() < end {
            thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!((rx.pop().unwrap() - 0.4).abs() < 1e-3);
    }
}
