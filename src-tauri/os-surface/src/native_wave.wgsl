// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// One full-surface pass: background, selection, level grid, the waveform
// columns built on the CPU from the peaks, and the playhead.

struct U {
    size: vec2<f32>,
    channels: f32,
    cols: f32,
    sel: vec2<f32>,
    ph: f32,
    scale: f32,
    bg: vec4<f32>,
    wave: vec4<f32>,
    selc: vec4<f32>,
    phc: vec4<f32>,
    grid: vec4<f32>,
    // Level lines as fractions of a lane's half height (a negative one is unused), then time lines as pixel columns.
    levels: array<vec4<f32>, 2>,
    times: array<vec4<f32>, 16>,
}

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var<storage, read> cols: array<vec2<f32>>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let x = pos.x;
    let y = pos.y;
    let n = max(u32(u.channels), 1u);
    let lane_h = u.size.y / f32(n);
    let ch = min(u32(y / lane_h), n - 1u);
    let top = f32(ch) * lane_h;
    let mid = top + lane_h * 0.5;
    let half_h = lane_h * 0.5 - 2.0 * u.scale;
    var c = u.bg.rgb;
    if (x >= u.sel.x && x < u.sel.y) {
        c = mix(c, u.selc.rgb, u.selc.a);
    }
    // Level lines above and below the middle, one pixel wide, at a third of the centre line's strength.
    for (var i = 0u; i < 8u; i = i + 1u) {
        let a = u.levels[i / 4u][i % 4u];
        if (a >= 0.0) {
            let up = floor(round(mid - a * half_h));
            let down = floor(round(mid + a * half_h));
            let row = floor(y);
            if (row == up || row == down) {
                c = mix(c, u.grid.rgb, u.grid.a * 0.33);
            }
        }
    }
    // Time lines down every lane, a little fainter.
    for (var i = 0u; i < 64u; i = i + 1u) {
        let t = u.times[i / 4u][i % 4u];
        if (t >= 0.0 && floor(x) == t) {
            c = mix(c, u.grid.rgb, u.grid.a * 0.28);
        }
    }
    if (abs(y - mid) < 0.5) {
        c = mix(c, u.grid.rgb, u.grid.a);
    }
    if (y - top < 1.0 && ch > 0u) {
        c = mix(c, u.grid.rgb, u.grid.a);
    }
    let ci = u32(x);
    if (ci < u32(u.cols)) {
        let mm = cols[ci * n + ch];
        let y_hi = mid - mm.y * half_h;
        let y_lo = max(mid - mm.x * half_h, y_hi + 1.0);
        if (y >= y_hi - 0.5 && y <= y_lo + 0.5) {
            c = u.wave.rgb;
        }
    }
    if (abs(x - u.ph) < 0.75) {
        c = u.phc.rgb;
    }
    return vec4<f32>(c, 1.0);
}
