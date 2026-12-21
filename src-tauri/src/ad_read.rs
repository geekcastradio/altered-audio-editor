// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The ad read check: which ad slot markers are more than the tolerance away from their contracted
//! length, and the one sentence the export notice adds about them. The Rust copy of `adReadIssues`
//! and `adReadNote` in `src/panels/markers/markers.ts`, tested against
//! `shared-fixtures/ad-read.json`.

use crate::js_compat::js_round;

/// Seconds an ad read may be off its contracted length before the export warns.
pub const AD_READ_TOLERANCE_S: f64 = 5.0;

/// The marker fields the check reads. Lengths are in samples.
#[derive(Debug, Clone, PartialEq)]
pub struct AdMarker {
    pub name: String,
    pub kind: String,
    pub duration: f64,
    pub contracted_duration: Option<f64>,
}

/// One ad slot that is off its contracted length, in seconds.
#[derive(Debug, Clone, PartialEq)]
pub struct AdReadIssue {
    pub name: String,
    pub contracted: f64,
    pub actual: f64,
}

/// Ad slots whose range is more than the tolerance away from the contracted length. A slot with no
/// contracted length, or with no range yet (a point), is skipped.
pub fn ad_read_issues(markers: &[AdMarker], rate: f64) -> Vec<AdReadIssue> {
    if rate.is_nan() || rate <= 0.0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for m in markers {
        let Some(c) = m.contracted_duration else {
            continue;
        };
        if m.kind != "ad_slot" || m.duration <= 0.0 {
            continue;
        }
        let contracted = c / rate;
        let actual = m.duration / rate;
        if (actual - contracted).abs() > AD_READ_TOLERANCE_S {
            out.push(AdReadIssue {
                name: m.name.clone(),
                contracted,
                actual,
            });
        }
    }
    out
}

/// One sentence for the export notice; empty when every read is close enough.
pub fn ad_read_note(markers: &[AdMarker], rate: f64) -> String {
    let issues = ad_read_issues(markers, rate);
    if issues.is_empty() {
        return String::new();
    }
    let fmt = |n: f64| format!("{} s", js_round(n));
    let list: Vec<String> = issues
        .iter()
        .take(3)
        .map(|i| {
            let name = if i.name.is_empty() {
                "Ad slot"
            } else {
                i.name.as_str()
            };
            format!(
                "{name} is {}, contracted {}",
                fmt(i.actual),
                fmt(i.contracted)
            )
        })
        .collect();
    let more = if issues.len() > 3 {
        format!(" and {} more", issues.len() - 3)
    } else {
        String::new()
    };
    format!(" Ad read length: {}{more}.", list.join("; "))
}
