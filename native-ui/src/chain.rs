// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Runs one of the app's own built-in effects (the Voice Chain's effects, from its source) over a
//! stretch of audio with the effect's default settings. The effect is picked by the name the
//! Effects menu shows.

use crate::dsp::effects::{build, catalog};
use crate::session::model::EffectSlot;

/// The id of the effect the menu item named `label` stands for.
pub fn effect_id(label: &str) -> Option<&'static str> {
    let all = catalog();
    let label = label.trim_end_matches("...");
    all.iter()
        .find(|e| e.name == label)
        .or_else(|| {
            all.iter()
                .find(|e| label.starts_with(e.name) || e.name.starts_with(label))
        })
        .map(|e| e.id)
}

/// The name of an effect, for the history list.
pub fn effect_name(id: &str) -> Option<&'static str> {
    catalog().iter().find(|e| e.id == id).map(|e| e.name)
}

/// An effect running over audio that arrives a piece at a time, with its delay lined up again (the
/// first frames it gives back are its delay, and are dropped; at the end it is fed silence to let
/// the delayed sound out). One that rings on (a reverb) is cut at the end of the stretch.
pub struct Run {
    fx: Box<dyn crate::dsp::effects::Processor>,
    delay: usize,
    skip: usize,
}

impl Run {
    pub fn new(
        id: &str,
        params: &std::collections::BTreeMap<String, f64>,
        rate: u32,
    ) -> Result<Self, String> {
        let slot: EffectSlot = serde_json::from_value(serde_json::json!({
            "id": uuid::Uuid::new_v4().to_string(),
            "effect": id,
            "enabled": true,
            "params": params,
            "preset": null,
        }))
        .map_err(|e| e.to_string())?;
        let fx = build(&slot, rate).ok_or("This effect cannot run here")?;
        let delay = fx.latency();
        Ok(Self {
            fx,
            delay,
            skip: delay * 2,
        })
    }

    /// Feeds a piece (stereo, interleaved) and gives back what comes out of it; `last` ends the run.
    pub fn feed(&mut self, piece: &[f32], last: bool) -> Vec<f32> {
        let mut work = piece.to_vec();
        if last {
            work.resize(work.len() + self.delay * 2, 0.0);
        }
        for block in work.chunks_mut(4096 * 2) {
            self.fx.process(block);
        }
        let drop = self.skip.min(work.len());
        self.skip -= drop;
        work.drain(..drop);
        work
    }
}

/// The effect as the piece-by-piece changer `WaveDoc::bake` takes.
pub fn running(
    id: &str,
    params: &std::collections::BTreeMap<String, f64>,
    rate: u32,
) -> Result<impl FnMut(&[f32], bool) -> Vec<f32>, String> {
    let mut run = Run::new(id, params, rate)?;
    Ok(move |piece: &[f32], last: bool| run.feed(piece, last))
}

/// Runs the effect `id` with its default settings over stereo, interleaved `audio` at `rate`, in
/// place.
pub fn apply(id: &str, audio: &mut [f32], rate: u32) -> Result<(), String> {
    apply_with(id, &Default::default(), audio, rate)
}

/// The same with settings: values by parameter key (a key left out keeps its default).
pub fn apply_with(
    id: &str,
    params: &std::collections::BTreeMap<String, f64>,
    audio: &mut [f32],
    rate: u32,
) -> Result<(), String> {
    let mut run = Run::new(id, params, rate)?;
    let mut out = run.feed(audio, false);
    out.extend(run.feed(&[], true));
    out.resize(audio.len(), 0.0);
    audio.copy_from_slice(&out);
    Ok(())
}

/// How one setting is drawn in an effect's dialog and where its control sits in the dialog's steps.
#[derive(Clone, Debug)]
pub struct Binding {
    pub key: &'static str,
    /// The step of the control (a range, a check box or a select's arrow).
    pub control: usize,
    /// The step of the text that shows its value, when it has one separate from the control.
    pub value: Option<usize>,
    pub min: f64,
    pub max: f64,
    pub default: f64,
    pub step: f64,
    pub log: bool,
    pub toggle: bool,
    pub choice: bool,
    pub unit: &'static str,
}

const ROWS: usize = 12;

/// The dialog for an effect's settings, made from the effect's own list of settings, and where each
/// setting's control is. The first twelve settings are shown. None for an effect with no settings.
pub fn dialog(id: &str) -> Option<(crate::dialogs::Snapshot, Vec<Binding>)> {
    use crate::dialogs::Op;
    let info = catalog().into_iter().find(|e| e.id == id)?;
    let params: Vec<_> = info
        .params
        .iter()
        .filter(|p| !p.hidden)
        .take(ROWS)
        .collect();
    if params.is_empty() {
        return None;
    }
    let (w, h) = (620.0f32, 140.0 + params.len() as f32 * 30.0);
    let (x0, y0) = ((1600.0 - w) / 2.0, (900.0 - h) / 2.0);
    let text = |t: &str, x: f32, y: f32, c: [u8; 4], s: f32, bold: bool| Op::Text {
        text: t.to_string(),
        x,
        y,
        w: 200.0,
        h: 20.0,
        s,
        wt: if bold { 600.0 } else { 400.0 },
        mono: false,
        c,
        input: false,
        boxx: 0.0,
        boxw: 0.0,
        empty: false,
    };
    let mut ops = vec![
        Op::Rect {
            x: 0.0,
            y: 0.0,
            w: 1600.0,
            h: 900.0,
            c: [0, 0, 0, 128],
            r: 0.0,
        },
        Op::Rect {
            x: x0,
            y: y0,
            w,
            h,
            c: [49, 49, 55, 255],
            r: 5.0,
        },
        Op::Stroke {
            x: x0,
            y: y0,
            w,
            h,
            c: [88, 88, 97, 255],
            r: 5.0,
            t: 1.0,
        },
        Op::Rect {
            x: x0 + 1.0,
            y: y0 + 1.0,
            w: w - 2.0,
            h: 40.0,
            c: [198, 199, 206, 255],
            r: 6.0,
        },
        text(
            info.name,
            x0 + 15.0,
            y0 + 11.0,
            [26, 26, 30, 255],
            14.0,
            true,
        ),
        text(
            "Settings apply to the selection, or to the whole file without one.",
            x0 + 15.0,
            y0 + 50.0,
            [166, 166, 174, 255],
            12.0,
            false,
        ),
    ];
    let mut bindings = Vec::new();
    for (n, p) in params.iter().enumerate() {
        let y = y0 + 80.0 + n as f32 * 30.0;
        ops.push(text(
            p.name,
            x0 + 15.0,
            y,
            [166, 166, 174, 255],
            13.0,
            false,
        ));
        let choice = !p.choices.is_empty();
        let (control, value);
        if choice {
            ops.push(Op::Rect {
                x: x0 + 215.0,
                y: y - 2.0,
                w: 250.0,
                h: 24.0,
                c: [41, 41, 46, 255],
                r: 3.0,
            });
            ops.push(Op::Stroke {
                x: x0 + 215.0,
                y: y - 2.0,
                w: 250.0,
                h: 24.0,
                c: [88, 88, 97, 255],
                r: 3.0,
                t: 1.0,
            });
            let shown = p
                .choices
                .get((p.default - p.min) as usize)
                .copied()
                .unwrap_or("");
            ops.push(text(
                shown,
                x0 + 224.0,
                y - 2.0,
                [222, 222, 226, 255],
                13.0,
                false,
            ));
            ops.push(Op::Arrow {
                x: x0 + 215.0,
                y: y - 2.0,
                w: 250.0,
                h: 24.0,
                options: p.choices.iter().map(|s| s.to_string()).collect(),
                sel: (p.default - p.min).max(0.0) as usize,
            });
            control = ops.len() - 1;
            value = None;
        } else if p.toggle {
            ops.push(Op::Check {
                x: x0 + 215.0,
                y: y + 1.0,
                w: 16.0,
                h: 16.0,
                on: p.default >= 0.5,
            });
            control = ops.len() - 1;
            ops.push(text(
                if p.default >= 0.5 { "On" } else { "Off" },
                x0 + 245.0,
                y,
                [222, 222, 226, 255],
                13.0,
                false,
            ));
            value = Some(ops.len() - 1);
        } else {
            let pos = if p.max > p.min {
                ((p.default - p.min) / (p.max - p.min)) as f32
            } else {
                0.0
            };
            ops.push(Op::Range {
                x: x0 + 215.0,
                y: y - 1.0,
                w: 250.0,
                h: 20.0,
                v: pos.clamp(0.0, 1.0),
            });
            control = ops.len() - 1;
            ops.push(text(
                &show(p.default, p.step, p.unit),
                x0 + 480.0,
                y,
                [222, 222, 226, 255],
                13.0,
                false,
            ));
            value = Some(ops.len() - 1);
        }
        bindings.push(Binding {
            key: p.key,
            control,
            value,
            min: p.min,
            max: p.max,
            default: p.default,
            step: p.step,
            log: p.log,
            toggle: p.toggle,
            choice,
            unit: p.unit,
        });
    }
    let by = y0 + h - 40.0;
    for (i, (label, primary)) in [("Cancel", false), ("Apply", true)].into_iter().enumerate() {
        let bx = x0 + w - 175.0 + i as f32 * 84.0;
        ops.push(Op::Rect {
            x: bx,
            y: by,
            w: 76.0,
            h: 26.0,
            c: if primary {
                [63, 169, 245, 255]
            } else {
                [59, 59, 66, 255]
            },
            r: 3.0,
        });
        ops.push(Op::Stroke {
            x: bx,
            y: by,
            w: 76.0,
            h: 26.0,
            c: if primary {
                [63, 169, 245, 255]
            } else {
                [88, 88, 97, 255]
            },
            r: 3.0,
            t: 1.0,
        });
        ops.push(Op::Button {
            x: bx,
            y: by,
            w: 76.0,
            h: 26.0,
            label: label.into(),
            primary,
            off: false,
        });
        ops.push(text(
            label,
            bx + 38.0 - 3.3 * label.len() as f32,
            by + 4.0,
            if primary {
                [255, 255, 255, 255]
            } else {
                [222, 222, 226, 255]
            },
            13.0,
            false,
        ));
    }
    // Ranges start where their setting's default is, on the setting's own scale.
    for b in &bindings {
        if let Some(Op::Range { v, .. }) = ops.get_mut(b.control) {
            *v = position_of(b, b.default) as f32;
        }
    }
    Some((
        crate::dialogs::Snapshot {
            title: info.name.to_string(),
            ops,
        },
        bindings,
    ))
}

static BINDINGS: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<String, std::sync::Arc<Vec<Binding>>>>,
> = std::sync::OnceLock::new();

/// Opens (makes, the first time) the settings dialog of an effect: the key to open it by, which is
/// the dialog's name in `dialogs::dialog_for`. None for an effect with no settings.
pub fn open(id: &str) -> Option<String> {
    let key = format!("effect:{id}");
    let map = BINDINGS.get_or_init(Default::default);
    let mut map = map.lock().ok()?;
    if !map.contains_key(&key) {
        let (snap, bindings) = dialog(id)?;
        crate::dialogs::register(&key, snap);
        map.insert(key.clone(), std::sync::Arc::new(bindings));
    }
    Some(key)
}

/// Where the settings of the dialog `key` are.
pub fn bindings(key: &str) -> Option<std::sync::Arc<Vec<Binding>>> {
    BINDINGS.get()?.lock().ok()?.get(key).cloned()
}

/// A value as the dialog shows it: the number with as many places as the step needs, and its unit.
pub fn show(v: f64, step: f64, unit: &str) -> String {
    let places = if step >= 1.0 {
        0
    } else if step >= 0.1 {
        1
    } else {
        2
    };
    if unit.is_empty() {
        format!("{v:.places$}")
    } else {
        format!("{v:.places$} {unit}")
    }
}

/// The setting a control position stands for: a range position (0 to 1) as a value, on the
/// effect's scale (logarithmic for frequencies and times) and snapped to its step.
pub fn value_at(b: &Binding, pos: f64) -> f64 {
    let pos = pos.clamp(0.0, 1.0);
    let raw = if b.log && b.min > 0.0 {
        b.min * (b.max / b.min).powf(pos)
    } else {
        b.min + (b.max - b.min) * pos
    };
    let snapped = if b.step > 0.0 {
        b.min + ((raw - b.min) / b.step).round() * b.step
    } else {
        raw
    };
    snapped.clamp(b.min, b.max)
}

/// The control position of a value, the other way round from `value_at`.
pub fn position_of(b: &Binding, v: f64) -> f64 {
    if b.max <= b.min {
        return 0.0;
    }
    if b.log && b.min > 0.0 {
        ((v / b.min).ln() / (b.max / b.min).ln()).clamp(0.0, 1.0)
    } else {
        ((v - b.min) / (b.max - b.min)).clamp(0.0, 1.0)
    }
}

/// The key of the list of effects a Voice Chain slot is chosen from.
pub const PICKER: &str = "effect-picker";

/// Makes (the first time) and registers the list of all the app's built-in effects as a dialog of
/// buttons in three columns, one per effect, and Cancel.
pub fn picker() -> &'static str {
    use crate::dialogs::Op;
    static MADE: std::sync::Once = std::sync::Once::new();
    MADE.call_once(|| {
        let all = catalog();
        let rows = all.len().div_ceil(3);
        let (w, h) = (676.0f32, 100.0 + rows as f32 * 28.0);
        let (x0, y0) = ((1600.0 - w) / 2.0, ((900.0 - h) / 2.0).max(10.0));
        let text = |t: &str, x: f32, y: f32, c: [u8; 4], bold: bool| Op::Text {
            text: t.to_string(),
            x,
            y,
            w: 200.0,
            h: 20.0,
            s: 13.0,
            wt: if bold { 600.0 } else { 400.0 },
            mono: false,
            c,
            input: false,
            boxx: 0.0,
            boxw: 0.0,
            empty: false,
        };
        let mut ops = vec![
            Op::Rect {
                x: 0.0,
                y: 0.0,
                w: 1600.0,
                h: 900.0,
                c: [0, 0, 0, 128],
                r: 0.0,
            },
            Op::Rect {
                x: x0,
                y: y0,
                w,
                h,
                c: [49, 49, 55, 255],
                r: 5.0,
            },
            Op::Stroke {
                x: x0,
                y: y0,
                w,
                h,
                c: [88, 88, 97, 255],
                r: 5.0,
                t: 1.0,
            },
            Op::Rect {
                x: x0 + 1.0,
                y: y0 + 1.0,
                w: w - 2.0,
                h: 40.0,
                c: [198, 199, 206, 255],
                r: 6.0,
            },
            text(
                "Add an effect to the Voice Chain",
                x0 + 15.0,
                y0 + 11.0,
                [26, 26, 30, 255],
                true,
            ),
        ];
        for (n, e) in all.iter().enumerate() {
            let (col, row) = (n % 3, n / 3);
            let (bx, by) = (
                x0 + 12.0 + col as f32 * 218.0,
                y0 + 52.0 + row as f32 * 28.0,
            );
            ops.push(Op::Rect {
                x: bx,
                y: by,
                w: 210.0,
                h: 24.0,
                c: [59, 59, 66, 255],
                r: 3.0,
            });
            ops.push(Op::Stroke {
                x: bx,
                y: by,
                w: 210.0,
                h: 24.0,
                c: [88, 88, 97, 255],
                r: 3.0,
                t: 1.0,
            });
            ops.push(Op::Button {
                x: bx,
                y: by,
                w: 210.0,
                h: 24.0,
                label: e.name.to_string(),
                primary: false,
                off: false,
            });
            ops.push(text(
                e.name,
                bx + 8.0,
                by + 3.0,
                [222, 222, 226, 255],
                false,
            ));
        }
        let by = y0 + h - 38.0;
        let bx = x0 + w - 88.0;
        ops.push(Op::Rect {
            x: bx,
            y: by,
            w: 76.0,
            h: 26.0,
            c: [59, 59, 66, 255],
            r: 3.0,
        });
        ops.push(Op::Stroke {
            x: bx,
            y: by,
            w: 76.0,
            h: 26.0,
            c: [88, 88, 97, 255],
            r: 3.0,
            t: 1.0,
        });
        ops.push(Op::Button {
            x: bx,
            y: by,
            w: 76.0,
            h: 26.0,
            label: "Cancel".into(),
            primary: false,
            off: false,
        });
        ops.push(text(
            "Cancel",
            bx + 20.0,
            by + 4.0,
            [222, 222, 226, 255],
            false,
        ));
        crate::dialogs::register(
            PICKER,
            crate::dialogs::Snapshot {
                title: "Add an effect".into(),
                ops,
            },
        );
    });
    PICKER
}

/// A Voice Chain as the piece-by-piece changer `WaveDoc::bake` takes: each piece goes through the
/// slots that are on and known, first to last. A slot the app does not have (a plug-in) is skipped.
pub fn chain_running(
    slots: &[crate::multitrack::Slot],
    rate: u32,
) -> impl FnMut(&[f32], bool) -> Vec<f32> {
    let mut runs: Vec<Run> = slots
        .iter()
        .filter(|s| s.enabled)
        .filter_map(|s| Run::new(&s.effect, &s.params, rate).ok())
        .collect();
    move |piece: &[f32], last: bool| {
        let mut out = piece.to_vec();
        for r in &mut runs {
            out = r.feed(&out, last);
        }
        out
    }
}

/// Runs one clip's audio through its track's Voice Chain (on a worker thread): the part of the file
/// the clip plays, as a new audio file the clip then plays from its start.
pub fn run_bake(job: &crate::shell::BakeJob) -> Option<crate::audio::Audio> {
    let mut f = chain_running(&job.slots, job.rate);
    let total = job.last.saturating_sub(job.first);
    crate::waveedit::bake_stream(
        total,
        job.rate,
        &mut |at, out| job.audio.read(job.first + at, out),
        0,
        total,
        false,
        &mut f,
    )
}
