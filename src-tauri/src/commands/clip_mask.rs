// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Frequency masks on clips: renders the masked copy before the interface
//! applies the mask, so playback never waits for it.

use tauri::async_runtime::spawn_blocking;
use tauri::State;

use super::session::OpenSession;
use crate::engine::clip_mask::{self, Job};
use crate::session::model::{Id, MaskBox};

/// Why a clip cannot take a mask, if it cannot.
pub fn refusal(clip: &crate::session::model::Clip, channels: u16) -> Option<&'static str> {
    if clip.reversed {
        Some("A reversed clip cannot take a mask yet.")
    } else if clip.looped.is_some() {
        Some("A looped clip cannot take a mask yet.")
    } else if clip.stretch.is_some() {
        Some("A stretched clip cannot take a mask yet.")
    } else if channels > 2 {
        Some("A mask works on mono and stereo files. Split the clip's channels first.")
    } else if !clip.effects.slots.iter().any(|s| s.enabled) {
        Some("Put an effect in the clip's Voice Chain first. The mask decides where it acts.")
    } else {
        None
    }
}

/// Renders the masked copy for `clip_id` with `boxes` and the clip's current
/// Voice Chain. Does not change the session.
#[tauri::command]
pub async fn clip_mask_prepare(
    open: State<'_, OpenSession>,
    clip_id: Id,
    boxes: Vec<MaskBox>,
) -> Result<(), String> {
    if boxes.is_empty() {
        return Err("Add a box first.".into());
    }
    let session = open.0.lock().map_err(|e| e.to_string())?.session.clone();
    spawn_blocking(move || {
        let clip = session
            .tracks
            .iter()
            .flat_map(|t| &t.clips)
            .find(|c| c.id == clip_id)
            .ok_or("That clip is gone.")?;
        let media = session
            .media_by_id(clip.media_id)
            .ok_or("The clip's file is not in the session.")?;
        if let Some(why) = refusal(clip, media.channels) {
            return Err(why.to_string());
        }
        let job = Job {
            path: &media.path,
            stream: media.stream,
            source_in: clip.source_in,
            source_out: clip.source_out,
            session_rate: session.sample_rate,
            boxes: &boxes,
            chain: &clip.effects,
        };
        clip_mask::prepare(&job).map(|_| ())
    })
    .await
    .map_err(|e| e.to_string())?
}
