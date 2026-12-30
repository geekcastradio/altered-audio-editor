// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Another language in the dialogs that are kept as laid out steps (`dialogs.rs`). Those hold a
//! paragraph as one step for each line, so the lines are put together again, looked up as a whole
//! and broken anew into the room the paragraph has. The number of steps stays the same, since what
//! is typed or ticked is kept by the number of its step.

use std::borrow::Cow;

use crate::dialogs::{Op, Snapshot, AWAY};
use crate::form::{measure, wrap};
use crate::lang::{is_on, tr};

/// The smallest a text is made to fit, as a share of its size.
const SMALLEST: f32 = 0.65;

/// The steps of one paragraph and the words of it. `scripts/language-list.mjs` puts lines together
/// by the same rule: it has to, or the words are not found.
fn paragraphs(d: &Snapshot) -> Vec<(Vec<usize>, String)> {
    let mut all: Vec<(Vec<usize>, String)> = Vec::new();
    for (i, op) in d.ops.iter().enumerate() {
        let Op::Text {
            text, input: false, ..
        } = op
        else {
            continue;
        };
        if let Some((steps, words)) = all.last_mut() {
            if steps.last() == Some(&(i.wrapping_sub(1))) && goes_on(&d.ops[i - 1], op) {
                steps.push(i);
                words.push(' ');
                words.push_str(text);
                continue;
            }
        }
        all.push((vec![i], text.clone()));
    }
    all
}

/// Where a text is on its page, in view or scrolled away.
fn in_page(y: f32) -> f32 {
    if y > AWAY / 2.0 {
        y - AWAY
    } else {
        y
    }
}

/// Whether `b` is the next line of the paragraph `a` is a line of.
fn goes_on(a: &Op, b: &Op) -> bool {
    match (a, b) {
        (
            Op::Text { x, y, s, wt, c, .. },
            Op::Text {
                x: x2,
                y: y2,
                s: s2,
                wt: wt2,
                c: c2,
                ..
            },
        ) => {
            // The edge of a scrolled page may have one line of a paragraph in view and the next not.
            let down = in_page(*y2) - in_page(*y);
            (x - x2).abs() < 0.6 && s == s2 && wt == wt2 && c == c2 && down > 0.0 && down <= s * 1.6
        }
        _ => false,
    }
}

/// How far to the right a text at (`x`, from `y` to `under`) may go: to the next thing beside it,
/// else to the edge of the dialog.
fn room(d: &Snapshot, x: f32, y: f32, under: f32) -> f32 {
    let mut end = f32::MAX;
    let mut edge = 0.0f32;
    for op in &d.ops {
        let (left, top, w, h) = match op {
            Op::Rect { x, y, w, h, .. } if *w < 1500.0 => {
                edge = edge.max(x + w);
                (*x, *y, *w, *h)
            }
            Op::Text {
                x,
                y,
                w,
                h,
                input: false,
                ..
            } => (*x, *y, *w, *h),
            Op::Text {
                boxx, y, boxw, h, ..
            } => (*boxx, *y, *boxw, *h),
            Op::Stroke { x, y, w, h, .. }
            | Op::Button { x, y, w, h, .. }
            | Op::Check { x, y, w, h, .. }
            | Op::Radio { x, y, w, h, .. }
            | Op::Range { x, y, w, h, .. }
            | Op::Arrow { x, y, w, h, .. } => (*x, *y, *w, *h),
            _ => continue,
        };
        let _ = w;
        if left > x + 2.0 && top < under - 2.0 && top + h > y + 2.0 {
            end = end.min(left - 5.0);
        }
    }
    end.min(edge - 20.0) - x
}

/// The button a text is the label of: its left edge and width.
fn button_of(d: &Snapshot, i: usize) -> Option<(f32, f32)> {
    let Op::Text { x, y, w, h, .. } = &d.ops[i] else {
        return None;
    };
    d.ops[..i].iter().rev().take(4).find_map(|o| match o {
        Op::Button {
            x: bx,
            y: by,
            w: bw,
            h: bh,
            ..
        } if *bw < 160.0
            && bx <= x
            && by <= &(y + 3.0)
            && bx + bw >= x + w
            && by + bh + 3.0 >= y + h =>
        {
            Some((*bx, *bw))
        }
        _ => None,
    })
}

/// The dialog in the language chosen, or as it is in English.
pub fn in_language(d: &Snapshot) -> Cow<'_, Snapshot> {
    if !is_on() {
        return Cow::Borrowed(d);
    }
    Cow::Owned(put_in(d, |s| match tr(s) {
        Cow::Owned(t) => Some(t),
        Cow::Borrowed(_) => None,
    }))
}

/// `d` with every paragraph that `said_for` knows said that way.
fn put_in(d: &Snapshot, said_for: impl Fn(&str) -> Option<String>) -> Snapshot {
    let mut out = d.clone();
    for (steps, words) in paragraphs(d) {
        let Some(said) = said_for(&words) else {
            continue;
        };
        let (Op::Text { x, y, s, wt, .. }, Op::Text { y: y2, h: h2, .. }) =
            (&d.ops[steps[0]], &d.ops[steps[steps.len() - 1]])
        else {
            continue;
        };
        let (x, size, strong) = (*x, *s, *wt >= 600.0);
        let button = button_of(d, steps[0]);
        let (top, under) = (in_page(*y), in_page(*y2) + h2);
        let wide = match button {
            Some((_, w)) => w - 8.0,
            None => room(d, x, top, under),
        };
        let mut now = size;
        let mut lines = wrap(&said, now, strong, wide);
        let fits = |l: &[String], s: f32| {
            l.len() <= steps.len() && l.iter().all(|t| measure(t, s, strong) <= wide)
        };
        while !fits(&lines, now) && now > size * SMALLEST {
            now -= 0.25;
            lines = wrap(&said, now, strong, wide);
        }
        // Still too long: what is left over goes on the last line, where it is cut at the edge.
        if lines.len() > steps.len() {
            let rest = lines.split_off(steps.len() - 1).join(" ");
            lines.push(rest);
        }
        for (n, i) in steps.iter().enumerate() {
            let line = lines.get(n).cloned().unwrap_or_default();
            if let Op::Text { text, s, x, w, .. } = &mut out.ops[*i] {
                *w = measure(&line, now, strong);
                if let Some((left, across)) = button {
                    *x = left + ((across - *w) / 2.0).max(2.0);
                }
                *s = now;
                *text = line;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialogs::{arranged, choices, dialog_for};
    use crate::shell::Scene;

    /// A paragraph half out of view at the edge of a scrolled page is still one paragraph.
    #[test]
    fn a_paragraph_at_the_edge_of_the_page_stays_whole() {
        let key = "Edit > Settings > Playback and Recording";
        let d = dialog_for(Scene::Multitrack, key).unwrap();
        let whole = |d: &Snapshot| -> Vec<String> {
            let mut all: Vec<String> = paragraphs(d).into_iter().map(|p| p.1).collect();
            all.sort();
            all
        };
        for n in 0..60 {
            let (now, _) = arranged(d, 1600.0, 900.0, n as f32 * 10.0);
            assert_eq!(whole(&now), whole(d), "scrolled {}", n * 10);
        }
    }

    /// Every dialog, in Spanish: the steps stay the same in number, and little is cut at the edge.
    #[test]
    fn the_dialogs_fit_in_spanish() {
        let es = crate::lang::read(None, "es").unwrap();
        let (mut said, mut long) = (0, Vec::new());
        for key in choices(Scene::Multitrack) {
            if key.contains("Show Log") || key.contains("User Guide") {
                continue;
            }
            let d = dialog_for(Scene::Multitrack, key).unwrap();
            let out = put_in(d, |s| es.get(s));
            assert_eq!(out.ops.len(), d.ops.len(), "{key}");
            for (steps, words) in paragraphs(d) {
                let Some(whole) = es.get(&words) else {
                    continue;
                };
                said += 1;
                let mut now = Vec::new();
                for i in &steps {
                    let Op::Text {
                        text, x, y, w, h, ..
                    } = &out.ops[*i]
                    else {
                        panic!("{key}: step {i} is no text now");
                    };
                    if button_of(d, steps[0]).is_none() && *w > room(d, *x, *y, y + h) + 1.0 {
                        long.push(format!("{key}: {text}"));
                    }
                    now.push(text.as_str());
                }
                let now = now.join(" ");
                assert_eq!(
                    now.split_whitespace().collect::<Vec<_>>(),
                    whole.split_whitespace().collect::<Vec<_>>(),
                    "{key}: words were lost"
                );
            }
        }
        assert!(said > 1000, "{said} phrases");
        for l in &long {
            println!("{l}");
        }
        assert!(
            long.len() * 100 <= said,
            "{} of {said} do not fit",
            long.len()
        );
    }
}
