// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Spectrum overview rules: how a whole file is cut into chunks, which chunks a view
//! needs, what is built first, and which overviews the memory cache drops. A Rust twin of
//! `src/panels/editor/spectrum-overview.ts`, checked against
//! `shared-fixtures/spectrum-overview.json` on both sides. Nothing in the app calls it yet;
//! it is ready for the native Spectrum view.

/// Rows of the overview picture.
pub const OVERVIEW_ROWS: u64 = 256;
/// The finest the overview goes: one column per this many samples.
pub const MIN_SAMPLES_PER_COLUMN: u64 = 512;
/// Columns worked out per request.
pub const CHUNK_COLUMNS: u64 = 1024;
/// One overview takes at most this share of the budget.
pub const MAX_SHARE: f64 = 0.4;
/// The opening stretch of a file that is made ready first.
pub const HEAD_SECONDS: u64 = 90;
/// Memory the overviews may use.
pub const OVERVIEW_BUDGET: u64 = 320 * 1024 * 1024;
/// An overview nobody has looked at for this long (ms) is dropped.
pub const OVERVIEW_MAX_IDLE_MS: f64 = 10.0 * 60.0 * 1000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    /// Samples per overview column.
    pub spc: u64,
    /// Samples one chunk covers.
    pub chunk_samples: u64,
    pub chunk_count: u64,
    /// Bytes the finished overview takes.
    pub bytes: u64,
}

/// How a file of `total` samples is cut up so the whole overview fits `share` of `budget_bytes`.
pub fn plan_overview(total: u64, budget_bytes: f64, rows: u64, share: f64) -> Plan {
    let max_columns = CHUNK_COLUMNS.max(((budget_bytes * share) / rows as f64).floor() as u64);
    let spc = MIN_SAMPLES_PER_COLUMN.max(total.div_ceil(max_columns));
    let chunk_samples = spc * CHUNK_COLUMNS;
    let chunk_count = 1.max(total.div_ceil(chunk_samples));
    let columns = total.div_ceil(spc);
    Plan {
        spc,
        chunk_samples,
        chunk_count,
        bytes: columns * rows,
    }
}

/// The chunk numbers that overlap `start..end`.
pub fn chunks_for(plan: &Plan, total: u64, start: u64, end: u64) -> Vec<u64> {
    let a = start / plan.chunk_samples;
    let last = start.max(total.min(end).saturating_sub(1));
    let b = (plan.chunk_count - 1).min(last / plan.chunk_samples);
    (a..=b).collect()
}

/// The chunks still to build. The opening stretch (`head_samples` from the start) comes
/// first, in order; the rest follow nearest the view's centre first. `built[i]` is true when
/// chunk `i` already exists.
pub fn build_order(built: &[bool], plan: &Plan, centre: f64, head_samples: u64) -> Vec<u64> {
    let todo: Vec<u64> = (0..built.len() as u64)
        .filter(|&i| !built[i as usize])
        .collect();
    let is_head = |i: u64| i * plan.chunk_samples < head_samples;
    let mid = |i: u64| (i as f64 + 0.5) * plan.chunk_samples as f64;
    let mut rest: Vec<u64> = todo.iter().copied().filter(|&i| !is_head(i)).collect();
    // A stable sort, like the one in the TypeScript.
    rest.sort_by(|&x, &y| {
        (mid(x) - centre)
            .abs()
            .partial_cmp(&(mid(y) - centre).abs())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut out: Vec<u64> = todo.into_iter().filter(|&i| is_head(i)).collect();
    out.extend(rest);
    out
}

/// One overview held in memory. Only the sizes are kept here; the picture bytes belong to
/// whoever draws it.
#[derive(Debug, Clone)]
pub struct Overview {
    pub file: String,
    pub key: String,
    pub plan: Plan,
    pub total: u64,
    /// Bytes of each chunk, `None` while it is not built.
    pub chunks: Vec<Option<u64>>,
    pub last_used: f64,
}

impl Overview {
    /// True when the overview has every chunk that `start..end` touches.
    pub fn covers(&self, start: u64, end: u64) -> bool {
        chunks_for(&self.plan, self.total, start, end)
            .iter()
            .all(|&i| self.chunks.get(i as usize).is_some_and(|c| c.is_some()))
    }

    pub fn bytes(&self) -> u64 {
        self.chunks.iter().flatten().sum()
    }
}

/// The overviews in memory. Over the budget, the one looked at longest ago goes first; one
/// not looked at for `max_idle_ms` goes whatever the budget. The one in use is never dropped.
pub struct OverviewCache {
    items: Vec<Overview>,
    budget_bytes: u64,
    max_idle_ms: f64,
}

impl OverviewCache {
    pub fn new(budget_bytes: u64, max_idle_ms: f64) -> Self {
        Self {
            items: Vec::new(),
            budget_bytes,
            max_idle_ms,
        }
    }

    pub fn get(&mut self, key: &str, now: f64) -> Option<&Overview> {
        let o = self.items.iter_mut().find(|o| o.key == key)?;
        o.last_used = now;
        Some(o)
    }

    /// Adds an overview, dropping older versions of the same file first. A key that is
    /// already held is replaced where it stands.
    pub fn put(&mut self, mut ov: Overview, now: f64) {
        self.items.retain(|o| o.file != ov.file || o.key == ov.key);
        ov.last_used = now;
        match self.items.iter().position(|o| o.key == ov.key) {
            Some(i) => self.items[i] = ov,
            None => self.items.push(ov),
        }
    }

    pub fn bytes(&self) -> u64 {
        self.items.iter().map(Overview::bytes).sum()
    }

    pub fn size(&self) -> usize {
        self.items.len()
    }

    /// Keys held, in insertion order.
    pub fn keys(&self) -> Vec<String> {
        self.items.iter().map(|o| o.key.clone()).collect()
    }

    /// Drops what has gone unused and what is over the budget. Returns the keys dropped.
    pub fn sweep(&mut self, now: f64, active_key: Option<&str>) -> Vec<String> {
        let mut dropped = Vec::new();
        let max_idle = self.max_idle_ms;
        self.items.retain(|o| {
            let drop = Some(o.key.as_str()) != active_key && now - o.last_used > max_idle;
            if drop {
                dropped.push(o.key.clone());
            }
            !drop
        });
        if self.bytes() > self.budget_bytes {
            let mut by_age: Vec<(String, f64)> = self
                .items
                .iter()
                .filter(|o| Some(o.key.as_str()) != active_key)
                .map(|o| (o.key.clone(), o.last_used))
                .collect();
            by_age.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
            for (k, _) in by_age {
                if self.bytes() <= self.budget_bytes {
                    break;
                }
                self.items.retain(|o| o.key != k);
                dropped.push(k);
            }
        }
        dropped
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_file_is_one_chunk() {
        let p = plan_overview(48_000, OVERVIEW_BUDGET as f64, OVERVIEW_ROWS, MAX_SHARE);
        assert_eq!(p.spc, MIN_SAMPLES_PER_COLUMN);
        assert_eq!(p.chunk_count, 1);
    }

    #[test]
    fn head_comes_first_then_nearest_centre() {
        let p = Plan {
            spc: 512,
            chunk_samples: 100,
            chunk_count: 6,
            bytes: 0,
        };
        let order = build_order(&[false, true, false, false, false, false], &p, 450.0, 250);
        assert_eq!(order, vec![0, 2, 4, 3, 5]);
    }
}
