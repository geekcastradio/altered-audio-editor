// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Hardware controllers (MIDI in, and feedback out). See `controllers.rs`.

use tauri::State;

use std::collections::{BTreeMap, HashSet};

use crate::controllers::{Controllers, Message};
use crate::engine::keys;
use crate::midi_edit::Clip;
use crate::midi_take;
use crate::session::model::{Id, Tempo, Track};
use crate::tempo_map;

/// The MIDI inputs connected now.
#[tauri::command]
pub fn controller_ports() -> Vec<String> {
    Controllers::ports()
}

/// Listens to exactly these inputs; returns the ones that opened.
#[tauri::command]
pub fn controller_open(names: Vec<String>, state: State<'_, Controllers>) -> Vec<String> {
    state.open(&names)
}

/// What the controllers sent since the last call.
#[tauri::command]
pub fn controller_events(state: State<'_, Controllers>) -> Vec<Message> {
    state.events()
}

/// Sends short MIDI messages back to a device (fader positions and lights),
/// for the input called `port`. Returns false when it has no output.
#[tauri::command]
pub fn controller_send(
    port: String,
    messages: Vec<Vec<u8>>,
    state: State<'_, Controllers>,
) -> bool {
    state.send(&port, &messages)
}

/// The armed MIDI tracks changed: their keyboards are listened to and their instruments heard.
/// `bound` is the notes the controller's list gives something else to do, as (channel, number).
#[tauri::command]
pub async fn keys_follow(
    tracks: Vec<Track>,
    tempo: Tempo,
    bound: HashSet<(u8, u8)>,
    state: State<'_, Controllers>,
) -> Result<(), String> {
    let armed = keys::armed_of(&tracks, |_, id| id.to_string());
    state.listen(keys::ports(&armed), keys::heard);
    keys::follow(armed, tempo, bound);
    Ok(())
}

/// Recording begins. True when a MIDI track is armed.
#[tauri::command]
pub fn keys_begin() -> bool {
    keys::begin()
}

/// Why the keyboard is not heard, once.
#[tauri::command]
pub fn keys_note() -> Option<String> {
    keys::take_note()
}

/// A track's MIDI clips, and the id and name for a new one.
#[derive(serde::Deserialize)]
pub struct Onto {
    clips: Vec<Clip>,
    id: Id,
    name: String,
}

/// Recording ended: each track that was played, with its clips as they are now. `range` is the
/// part of the session that was recorded, in seconds.
#[tauri::command]
pub fn keys_finish(
    range: (f64, f64),
    tempo: tempo_map::Tempo,
    tracks: BTreeMap<String, Onto>,
) -> BTreeMap<String, Vec<Clip>> {
    keys::finish()
        .into_iter()
        .filter_map(|(key, played)| {
            let on = tracks.get(&key)?;
            let id = on.id.to_string();
            let clips = midi_take::place(&on.clips, &played, range, &tempo, &id, &on.name)?;
            Some((key, clips))
        })
        .collect()
}
