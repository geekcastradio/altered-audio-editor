// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Track and bus automation: volume, pan and effect settings moving over
//! the session's timeline, from each track's and bus's envelopes.
//!
//! A volume envelope takes the fader's place while it plays (Read), as
//! a pan envelope takes the pan's. Effect settings move every 256 frames,
//! as clip effect automation does. Values hold flat before the first
//! point and after the last, and move in straight lines between points.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use super::graph::Place;
use super::plan::{to_out, ParamLane};
use crate::session::model::{
    EffectChain, EffectSlot, Envelope, EnvelopeTarget, Id, PanLaw, Send, Session, SpaceParam, Track,
};

/// A setting that can be taken over by hand while its lane plays.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum LiveKey {
    Volume,
    Pan,
    Param(Id, String),
}

type LiveMap = HashMap<(Id, LiveKey), f32>;

fn live_map() -> &'static Mutex<LiveMap> {
    static M: OnceLock<Mutex<LiveMap>> = OnceLock::new();
    M.get_or_init(|| Mutex::new(HashMap::new()))
}

/// While recording automation, the setting a hand holds (a fader, a pan or
/// an effect control) replaces its lane's value, so the take is heard as it
/// is played. `None` gives the setting back to its lane.
pub fn set_live(strip: Id, key: LiveKey, value: Option<f32>) {
    if let Ok(mut m) = live_map().lock() {
        match value {
            Some(v) => {
                m.insert((strip, key), v);
            }
            None => {
                m.remove(&(strip, key));
            }
        }
    }
}

/// Gives every setting back to its lane (a take ended).
pub fn clear_live() {
    if let Ok(mut m) = live_map().lock() {
        m.clear();
    }
}

/// The held settings of one strip. Read once a block on the render thread;
/// a busy table counts as nothing held for that block.
fn live_of(strip: Id) -> Vec<(LiveKey, f32)> {
    // In a test another one may be at the table, and what is held there must still be seen.
    #[cfg(test)]
    let table = live_map().lock();
    #[cfg(not(test))]
    let table = live_map().try_lock();
    match table {
        Ok(m) if !m.is_empty() => m
            .iter()
            .filter(|((s, _), _)| *s == strip)
            .map(|((_, k), v)| (k.clone(), *v))
            .collect(),
        _ => Vec::new(),
    }
}

/// Lowest volume a lane reaches: at or below it is silence.
const SILENT_DB: f32 = -59.9;

/// The envelopes that play: on, and with at least one point.
fn playing(envs: &[Envelope]) -> impl Iterator<Item = &Envelope> {
    envs.iter().filter(|e| e.enabled && !e.points.is_empty())
}

/// True when a lane moves the whole chain: its gains, its mix or its power.
pub fn moves_chain(envs: &[Envelope]) -> bool {
    playing(envs).any(|e| own_lane(e).is_some())
}

/// The setting of the whole chain an envelope moves, if it does. Its slot is a nil id.
fn own_lane(e: &Envelope) -> Option<&str> {
    match &e.target {
        EnvelopeTarget::EffectParam { slot_id, param } if slot_id.is_nil() => Some(param),
        _ => None,
    }
}

/// The session made ready for lanes that move a whole chain. A chain that is switched off or empty
/// takes no part in the mix, so such a lane would do nothing; here the chain is on when a power
/// lane decides that, and has an effect that changes nothing when it is empty. None when no such
/// lane plays.
pub fn with_moved_chains(s: &Session) -> Option<Session> {
    let clips = |t: &Track| t.clips.iter().any(|c| moves_chain(&c.envelopes));
    let any = s
        .tracks
        .iter()
        .any(|t| moves_chain(&t.envelopes) || clips(t))
        || s.buses.iter().any(|b| moves_chain(&b.envelopes));
    if !any {
        return None;
    }
    let mut s = s.clone();
    for t in &mut s.tracks {
        ready(t.id, &mut t.effects, &t.envelopes);
        for c in &mut t.clips {
            ready(c.id, &mut c.effects, &c.envelopes);
        }
    }
    for b in &mut s.buses {
        ready(b.id, &mut b.effects, &b.envelopes);
    }
    Some(s)
}

fn ready(owner: Id, chain: &mut EffectChain, envs: &[Envelope]) {
    if !moves_chain(envs) {
        return;
    }
    chain.enabled |= playing(envs).any(|e| own_lane(e) == Some("power"));
    if !chain.enabled || chain.slots.iter().any(|x| x.enabled) {
        return;
    }
    let idle = EffectSlot {
        // The same every time, so playback does not start over.
        id: Id::from_u128(owner.as_u128() ^ 0x6368_6169_6e00),
        effect: "altaudio.gain".into(),
        enabled: true,
        params: Default::default(),
        preset: None,
        sidechain: None,
        plugin_state: None,
        data: None,
        position: None,
    };
    chain.slots.insert(0, idle);
}

/// True when any envelope of a track or bus plays.
pub fn has_automation(envs: &[Envelope]) -> bool {
    playing(envs).next().is_some()
}

/// True when a volume envelope plays (the fader is set aside).
pub fn automates_volume(envs: &[Envelope]) -> bool {
    playing(envs).any(|e| e.target == EnvelopeTarget::Volume)
}

/// True when a pan envelope plays (the pan is set aside).
pub fn automates_pan(envs: &[Envelope]) -> bool {
    playing(envs).any(|e| e.target == EnvelopeTarget::Pan)
}

fn lane(e: &Envelope, session_rate: u32, out_rate: u32) -> ParamLane {
    let (slot, param) = match &e.target {
        EnvelopeTarget::EffectParam { slot_id, param } => (*slot_id, param.clone()),
        _ => (crate::session::model::Id::nil(), String::new()),
    };
    ParamLane {
        slot,
        param,
        points: e
            .points
            .iter()
            .map(|p| (to_out(p.position, session_rate, out_rate), p.value as f32))
            .collect(),
    }
}

/// A strip's automation, ready to play, with its scratch.
#[derive(Default)]
pub struct StripAuto {
    /// The track or bus this is for (for hand-held settings).
    pub strip: Id,
    /// How the pan lane divides the sound.
    pub law: PanLaw,
    volume: Option<ParamLane>,
    pan: Option<ParamLane>,
    pub params: Vec<ParamLane>,
    /// 3D Space sessions: settings of the spot that move.
    pub space: Vec<(SpaceParam, ParamLane)>,
    /// Per send: true when it follows the fader (and so the volume lane).
    post: Vec<bool>,
    /// Per frame of the last block: volume gain, and pan as left and right.
    pub vol: Vec<f32>,
    pub pan_lr: Vec<[f32; 2]>,
}

impl StripAuto {
    /// The automation for a track's or bus's envelopes and sends, or None
    /// when nothing moves.
    pub fn new(
        envs: &[Envelope],
        sends: &[Send],
        session_rate: u32,
        out_rate: u32,
    ) -> Option<StripAuto> {
        if !has_automation(envs) {
            return None;
        }
        let mut a = StripAuto {
            post: sends.iter().map(|s| !s.pre_fader).collect(),
            ..StripAuto::default()
        };
        for e in playing(envs) {
            match e.target {
                EnvelopeTarget::Volume => a.volume = Some(lane(e, session_rate, out_rate)),
                EnvelopeTarget::Pan => a.pan = Some(lane(e, session_rate, out_rate)),
                EnvelopeTarget::EffectParam { .. } => {
                    a.params.push(lane(e, session_rate, out_rate))
                }
                EnvelopeTarget::Space { param } => {
                    a.space.push((param, lane(e, session_rate, out_rate)))
                }
            }
        }
        Some(a)
    }

    /// The spot at timeline frame `pos`: `base` with the automated settings
    /// in place. None when no spot setting moves. (Worked out once a block
    /// on the render thread, which mixes ahead of the speakers.)
    pub fn place_at(&self, base: &Place, pos: u64) -> Option<Arc<Place>> {
        if self.space.is_empty() {
            return None;
        }
        let mut spot = base.pos;
        for (param, l) in &self.space {
            param.set(&mut spot, f64::from(l.value_at(pos)));
        }
        Some(Arc::new(Place::at(base.layout, &spot, base.stereo)))
    }

    /// An effect setting's value at timeline frame `frame`: the one held by
    /// hand when there is one, otherwise its lane's.
    pub fn param_value(&self, held: &[(LiveKey, f32)], lane: &ParamLane, frame: u64) -> f32 {
        held.iter()
            .find(|(k, _)| matches!(k, LiveKey::Param(s, p) if *s == lane.slot && *p == lane.param))
            .map_or_else(|| lane.value_at(frame), |(_, v)| *v)
    }

    /// The settings of this strip held by hand right now.
    pub fn held(&self) -> Vec<(LiveKey, f32)> {
        live_of(self.strip)
    }

    pub fn moves_level(&self) -> bool {
        self.volume.is_some() || self.pan.is_some()
    }

    /// Works out the volume and pan for `frames` frames from timeline frame `pos`.
    pub fn fill(&mut self, pos: u64, frames: usize) {
        self.vol.clear();
        self.pan_lr.clear();
        let held = live_of(self.strip);
        let held_vol = held
            .iter()
            .find(|(k, _)| *k == LiveKey::Volume)
            .map(|(_, v)| *v);
        let held_pan = held
            .iter()
            .find(|(k, _)| *k == LiveKey::Pan)
            .map(|(_, v)| *v);
        for f in 0..frames {
            let at = pos + f as u64;
            let v = match &self.volume {
                Some(l) => {
                    let db = held_vol.unwrap_or_else(|| l.value_at(at));
                    if db <= SILENT_DB {
                        0.0
                    } else {
                        10f32.powf(db / 20.0)
                    }
                }
                None => 1.0,
            };
            self.vol.push(v);
            let p = match &self.pan {
                Some(l) => super::graph::balance(
                    f64::from(held_pan.unwrap_or_else(|| l.value_at(at))),
                    self.law,
                ),
                None => [1.0, 1.0],
            };
            self.pan_lr.push(p);
        }
    }

    /// Applies the automated level to one route's sound: the output gets
    /// volume and pan; a send after the fader gets the volume.
    pub fn apply(&self, route: usize, buf: &mut [f32]) {
        if !self.moves_level() {
            return;
        }
        let post = route == 0 || self.post.get(route - 1).copied().unwrap_or(true);
        if !post {
            return;
        }
        for (i, f) in buf.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let v = self.vol.get(i).copied().unwrap_or(1.0);
            let [l, r] = if route == 0 {
                self.pan_lr.get(i).copied().unwrap_or([1.0, 1.0])
            } else {
                [1.0, 1.0]
            };
            f[0] *= v * l;
            f[1] *= v * r;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::model::{new_id, EnvelopeCurve, EnvelopePoint};

    fn env(target: EnvelopeTarget, pts: &[(u64, f64)]) -> Envelope {
        Envelope {
            id: new_id(),
            target,
            enabled: true,
            points: pts
                .iter()
                .map(|&(position, value)| EnvelopePoint {
                    position,
                    value,
                    curve: EnvelopeCurve::Linear,
                })
                .collect(),
            height: None,
        }
    }

    #[test]
    fn volume_and_pan_follow_their_lanes() {
        let envs = vec![
            env(EnvelopeTarget::Volume, &[(0, 0.0), (1_000, -6.0206)]),
            env(EnvelopeTarget::Pan, &[(0, -100.0)]),
        ];
        let mut a = StripAuto::new(&envs, &[], 1_000, 1_000).unwrap();
        a.fill(1_000, 2);
        assert!((a.vol[0] - 0.5).abs() < 1e-3);
        assert_eq!(a.pan_lr[0], [1.0, 0.0]);
        let mut buf = vec![1.0, 1.0, 1.0, 1.0];
        a.apply(0, &mut buf);
        assert!((buf[0] - 0.5).abs() < 1e-3 && buf[1] == 0.0);
        // Empty or switched-off envelopes leave the strip alone.
        let mut off = env(EnvelopeTarget::Volume, &[(0, -20.0)]);
        off.enabled = false;
        assert!(StripAuto::new(&[off, env(EnvelopeTarget::Pan, &[])], &[], 1_000, 1_000).is_none());
    }

    /// The table is one for the whole program, and `clear_live` empties it for everybody: the
    /// tests that hold something take turns.
    fn alone() -> std::sync::MutexGuard<'static, ()> {
        static TURN: Mutex<()> = Mutex::new(());
        TURN.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn a_held_setting_replaces_its_lane() {
        let _turn = alone();
        let strip = new_id();
        let envs = vec![
            env(EnvelopeTarget::Volume, &[(0, 0.0), (1_000, -6.0206)]),
            env(EnvelopeTarget::Pan, &[(0, -100.0)]),
        ];
        let mut a = StripAuto::new(&envs, &[], 1_000, 1_000).unwrap();
        a.strip = strip;
        set_live(strip, LiveKey::Volume, Some(-20.0));
        a.fill(1_000, 1);
        assert!((a.vol[0] - 0.1).abs() < 1e-3, "{}", a.vol[0]);
        // Pan was not held: its lane still plays.
        assert_eq!(a.pan_lr[0], [1.0, 0.0]);
        set_live(strip, LiveKey::Volume, None);
        a.fill(1_000, 1);
        assert!((a.vol[0] - 0.5).abs() < 1e-3);
        // Another strip's hold does nothing here.
        set_live(new_id(), LiveKey::Volume, Some(-60.0));
        a.fill(1_000, 1);
        assert!((a.vol[0] - 0.5).abs() < 1e-3);
        clear_live();
    }

    #[test]
    fn a_held_effect_setting_replaces_its_lane() {
        let _turn = alone();
        let strip = new_id();
        let slot = new_id();
        let envs = vec![env(
            EnvelopeTarget::EffectParam {
                slot_id: slot,
                param: "gain".into(),
            },
            &[(0, 1.0), (1_000, 3.0)],
        )];
        let mut a = StripAuto::new(&envs, &[], 1_000, 1_000).unwrap();
        a.strip = strip;
        let lane = a.params[0].clone();
        assert_eq!(a.param_value(&a.held(), &lane, 500), 2.0);
        set_live(strip, LiveKey::Param(slot, "gain".into()), Some(9.0));
        assert_eq!(a.param_value(&a.held(), &lane, 500), 9.0);
        clear_live();
    }

    #[test]
    fn a_lane_for_the_whole_chain_makes_it_ready() {
        use crate::session::model::{ChannelLayout, Session, Track};
        let mut s = Session::new("t", 48_000);
        let mut t = Track::new("Voice", ChannelLayout::Mono);
        t.effects.enabled = false;
        s.tracks.push(t);
        assert!(with_moved_chains(&s).is_none());
        let own = |param: &str| {
            let param = param.to_string();
            let slot_id = Id::nil();
            env(EnvelopeTarget::EffectParam { slot_id, param }, &[(0, 1.0)])
        };
        // A gain lane leaves a chain that is off alone.
        s.tracks[0].envelopes = vec![own("input_gain")];
        let r = with_moved_chains(&s).unwrap();
        assert!(!r.tracks[0].effects.enabled && r.tracks[0].effects.slots.is_empty());
        // A power lane decides for itself, and there is something to play it through.
        s.tracks[0].envelopes.push(own("power"));
        let (a, b) = (with_moved_chains(&s), with_moved_chains(&s));
        let chain = &a.as_ref().unwrap().tracks[0].effects;
        assert!(chain.enabled && chain.slots.len() == 1);
        assert_eq!(a, b, "the same every time");
    }

    #[test]
    fn a_space_lane_moves_the_spot() {
        use crate::session::model::{SpaceLayout, SpacePos};
        let envs = vec![env(
            EnvelopeTarget::Space {
                param: SpaceParam::X,
            },
            &[(0, -1.0), (1_000, 1.0)],
        )];
        let a = StripAuto::new(&envs, &[], 1_000, 1_000).unwrap();
        assert!(!a.moves_level());
        let base = Place::at(SpaceLayout::Surround51, &SpacePos::default(), false);
        // Mono at the front: from the left speaker to the right one.
        let start = a.place_at(&base, 0).unwrap();
        let end = a.place_at(&base, 1_000).unwrap();
        assert!(
            start.bed[0][0] > 0.4 && start.bed[0][1].abs() < 1e-6,
            "{:?}",
            start.bed
        );
        assert!(
            end.bed[0][1] > 0.4 && end.bed[0][0].abs() < 1e-6,
            "{:?}",
            end.bed
        );
        // The settings that do not move keep the spot's own.
        assert_eq!(start.pos.y, 1.0);
    }
}
