// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Clip > Mask to Frequency Range: the clip's Voice Chain acts only inside a box of time and
//! frequency. The rules for the box (`clip_mask.rs`) and the masked copy the clip plays from
//! (`engine/clip_mask.rs`) are the app's own.

use crate::clip_mask::{describe_box, mask_box, MaskFields};
use crate::engine::clip_mask::{prepare, Job};
use crate::form::Form;
use crate::modal::{foot, Foot, Kind, Modal};
use crate::multitrack::MaskPart;
use crate::shell::View;
use crate::theme::*;
use serde_json::json;

const NOT_ONE: &str = "Select one clip that is not locked, reversed, looped or stretched, and put an effect in its Voice Chain.";

#[derive(Clone, Debug)]
pub struct MaskBox {
    at: (usize, usize),
    name: String,
    /// The clip's length in session samples, and the session's rate.
    length: f64,
    rate: f64,
    fields: MaskFields,
}

impl MaskBox {
    pub(crate) fn body(&self, busy: bool, f: &mut Form) {
        f.para(
            &format!(
                "{}: the clip's Voice Chain will change the sound only inside this box.",
                self.name
            ),
            TEXT_DIM,
        );
        let v = &self.fields;
        for (label, value, act) in [
            ("From (s)", v.start_seconds, "start"),
            ("To (s)", v.end_seconds, "end"),
            ("Low (Hz)", v.low_hz, "low"),
            ("High (Hz)", v.high_hz, "high"),
        ] {
            let b = f.row(label, 90.0);
            let shown = (value * 1000.0).round() / 1000.0;
            f.field(b, &shown.to_string(), &format!("number:{act}"));
        }
        let covers = mask_box(self.fields, self.length, self.rate);
        f.para(
            &format!("Box: {}", describe_box(covers, self.rate)),
            TEXT_DIM,
        );
        if busy {
            f.para("Rendering the masked sound...", TEXT_DIM);
        }
    }

    pub(crate) fn feet() -> Vec<Foot> {
        vec![
            foot("Cancel", "close"),
            foot("Apply Mask", "mask-apply").main(),
        ]
    }

    pub(crate) fn typed(&mut self, what: &str, text: &str) {
        let Ok(n) = text.trim().parse::<f64>() else {
            return;
        };
        match what {
            "start" => self.fields.start_seconds = n,
            "end" => self.fields.end_seconds = n,
            "low" => self.fields.low_hz = n,
            _ => self.fields.high_hz = n,
        }
    }
}

impl View {
    /// The one selected clip that can take a mask.
    pub(crate) fn maskable(&self) -> Option<(usize, usize)> {
        let [at] = self.chosen_clips()[..] else {
            return None;
        };
        let c = self.tracks.get(at.0)?.clips.get(at.1)?;
        (!c.locked
            && !c.more.reversed
            && c.looped.is_none()
            && c.stretch.is_none()
            && c.chain.iter().any(|s| s.enabled))
        .then_some(at)
    }

    pub(crate) fn open_mask(&mut self) {
        let Some(at) = self.maskable() else {
            self.chosen = Some(NOT_ONE.into());
            return;
        };
        let rate = match self.session_now() {
            Ok(s) => f64::from(s.sample_rate),
            Err(e) => return self.went_wrong(&e),
        };
        let c = &self.tracks[at.0].clips[at.1];
        let m = c.more.mask.first().copied().unwrap_or(MaskPart {
            from: 0.0,
            to: f64::from(c.length),
            low: 0.0,
            high: 180.0,
        });
        let kind = Kind::Mask(MaskBox {
            at,
            name: c.name.clone(),
            length: f64::from(c.length) * rate,
            rate,
            fields: MaskFields {
                start_seconds: m.from,
                end_seconds: m.to,
                low_hz: m.low,
                high_hz: m.high,
            },
        });
        self.close_modal();
        self.dialog = None;
        self.modal = Some(Modal { kind, job: None });
    }

    pub(crate) fn mask_act(&mut self, what: &str) {
        if what != "mask-apply" {
            return;
        }
        let Some(Kind::Mask(m)) = self.modal.as_ref().map(|m| &m.kind) else {
            return;
        };
        let (at, rate) = (m.at, m.rate as u32);
        let b = mask_box(m.fields, m.length, m.rate);
        let b = crate::session::model::MaskBox {
            start: b.start as u64,
            end: b.end as u64,
            low_hz: b.low_hz,
            high_hz: b.high_hz,
        };
        self.capture_plugins();
        let session = match self.session_on_disk(rate) {
            Ok(s) => s,
            Err(e) => return self.went_wrong(&e),
        };
        // The copy is made before the mask is set, so playing never waits for it.
        self.modal_work(move |_| {
            let made = render(&session, at, b);
            Box::new(move |v: &mut View| match made {
                Ok(()) => {
                    v.close_modal();
                    v.set_mask(&[at], Some(b));
                }
                Err(e) => v.went_wrong(&e),
            })
        });
    }

    pub(crate) fn remove_mask(&mut self) {
        let masked: Vec<_> = self
            .chosen_clips()
            .into_iter()
            .filter(|(i, j)| {
                let c = &self.tracks[*i].clips[*j];
                !c.locked && !c.more.mask.is_empty()
            })
            .collect();
        self.set_mask(&masked, None);
    }

    fn set_mask(&mut self, at: &[(usize, usize)], b: Option<crate::session::model::MaskBox>) {
        let label = if b.is_some() {
            "Mask Clip"
        } else {
            "Remove Mask"
        };
        let keep = self.chosen_clips();
        self.run_ops_said(label, "Select a masked clip.", |s, _| {
            let changes: Vec<_> = at
                .iter()
                .filter_map(|c| View::clip_id(s, *c))
                .map(|id| match &b {
                    Some(b) => json!({ "id": id, "spectral_mask": { "boxes": [b] } }),
                    None => json!({ "id": id, "clear_spectral_mask": true }),
                })
                .collect();
            Ok(if changes.is_empty() {
                Vec::new()
            } else {
                vec![json!({ "op": "set_clips", "changes": changes })]
            })
        });
        self.choose_clips(&keep);
    }
}

/// Makes the masked copy of one clip.
fn render(
    session: &crate::session::model::Session,
    at: (usize, usize),
    b: crate::session::model::MaskBox,
) -> Result<(), String> {
    let clip = session
        .tracks
        .get(at.0)
        .and_then(|t| t.clips.get(at.1))
        .ok_or("That clip is gone.")?;
    let media = session
        .media_by_id(clip.media_id)
        .ok_or("The clip's file is not in the session.")?;
    if media.channels > 2 {
        return Err(
            "A mask works on mono and stereo files. Split the clip's channels first.".into(),
        );
    }
    prepare(&Job {
        path: &media.path,
        stream: media.stream,
        source_in: clip.source_in,
        source_out: clip.source_out,
        session_rate: session.sample_rate,
        boxes: &[b],
        chain: &clip.effects,
    })
    .map(|_| ())
}
