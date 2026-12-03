// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Reads a time typed into the position clock. Mirrors `src/panels/editor/time-entry.ts`;
//! both read `shared-fixtures/time-entry.json`.

fn whole(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn secs(s: &str) -> bool {
    match s.split_once('.') {
        None => whole(s),
        Some((a, b)) => whole(a) && whole(b),
    }
}

/// A time typed as `90`, `1:30`, `1:02:03.5` or `h:m:s:f`, in samples, or None when it is not a time.
/// `samples_format` makes a plain whole number mean samples. Minutes and seconds after the first part
/// must be under 60 and frames under `fps`.
pub fn parse_time(text: &str, rate: f64, samples_format: bool, fps: f64) -> Option<i64> {
    let t = text.trim();
    if t.is_empty() || rate.is_nan() || rate <= 0.0 {
        return None;
    }
    let parts: Vec<&str> = t.split([':', ';']).collect();
    if parts.len() > 4 {
        return None;
    }
    if parts.len() == 1 {
        if samples_format {
            return if whole(t) {
                t.parse::<f64>().ok().map(|n| n as i64)
            } else {
                None
            };
        }
        return if secs(t) {
            Some(round(t.parse::<f64>().ok()? * rate))
        } else {
            None
        };
    }
    let has_frames = parts.len() == 4;
    let lead = if has_frames { &parts[..3] } else { &parts[..] };
    let last = lead[lead.len() - 1];
    if !(if has_frames { whole(last) } else { secs(last) }) {
        return None;
    }
    if !lead[..lead.len() - 1].iter().all(|p| whole(p)) {
        return None;
    }
    let nums: Vec<f64> = lead
        .iter()
        .map(|p| p.parse::<f64>().unwrap_or(f64::NAN))
        .collect();
    if nums.iter().skip(1).any(|n| *n >= 60.0) {
        return None;
    }
    let mut seconds = 0.0;
    for n in &nums {
        seconds = seconds * 60.0 + n;
    }
    if has_frames {
        let frames = parts[3];
        if !whole(frames) || fps.is_nan() || fps <= 0.0 {
            return None;
        }
        let f: f64 = frames.parse().ok()?;
        if f >= fps {
            return None;
        }
        seconds += f / fps;
    }
    Some(round(seconds * rate))
}

/// Round half up, as JavaScript's Math.round does for these positive values.
fn round(v: f64) -> i64 {
    (v + 0.5).floor() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_seconds_and_minutes() {
        assert_eq!(parse_time("90", 48000.0, false, 30.0), Some(4_320_000));
        assert_eq!(parse_time("1:30", 48000.0, false, 30.0), Some(4_320_000));
        assert_eq!(parse_time("1:75", 48000.0, false, 30.0), None);
    }
}
