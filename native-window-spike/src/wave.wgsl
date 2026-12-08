// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// One instanced quad per pixel column. Each column reads the peak blocks it covers and
// draws from their lowest to their highest value, so the cost follows the window width.

struct U {
    start: f32,       // first block at the left edge
    per_px: f32,      // blocks per pixel
    width: f32,
    height: f32,
    playhead_px: f32, // x of the playhead, or -1
    blocks: f32,
    _a: f32,
    _b: f32,
};

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var<storage, read> peaks: array<vec2<f32>>;

struct Out {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32, @builtin(instance_index) col: u32) -> Out {
    var lo = 0.0;
    var hi = 0.0;
    let first = u.start + f32(col) * u.per_px;
    let count = max(1.0, u.per_px);
    // At most 256 reads per column; very zoomed out views step over blocks.
    let step = max(1.0, floor(count / 256.0));
    var b = first;
    if (u.per_px < 1.0) {
        // Zoomed in past one block per pixel: blend the two nearest blocks so the
        // outline is smooth instead of stepping.
        let i0 = max(floor(first), 0.0);
        let f = clamp(first - i0, 0.0, 1.0);
        let last = u.blocks - 1.0;
        if (first >= 0.0 && i0 < last) {
            let pa = peaks[u32(i0)];
            let pb = peaks[u32(min(i0 + 1.0, last))];
            lo = min(0.0, mix(pa.x, pb.x, f));
            hi = max(0.0, mix(pa.y, pb.y, f));
        }
        b = first + count; // skip the block loop below
    }
    for (var i = 0u; i < 256u; i = i + 1u) {
        if (b >= first + count || b >= u.blocks) { break; }
        if (b >= 0.0) {
            let p = peaks[u32(b)];
            lo = min(lo, p.x);
            hi = max(hi, p.y);
        }
        b = b + step;
    }
    // Corner of the quad: 0..5 as two triangles.
    var cx = array<f32, 6>(0.0, 1.0, 0.0, 0.0, 1.0, 1.0);
    var cy = array<f32, 6>(0.0, 0.0, 1.0, 1.0, 0.0, 1.0);
    let x = (f32(col) + cx[vi]) / u.width * 2.0 - 1.0;
    let mid = u.height * 0.5;
    let is_play = abs(f32(col) - u.playhead_px) < 1.0;
    let ypx = select(mid - mix(hi, lo, cy[vi]) * mid * 0.8, cy[vi] * u.height, is_play);
    let y = 1.0 - ypx / u.height * 2.0;
    var o: Out;
    o.pos = vec4<f32>(x, y, 0.0, 1.0);
    o.color = select(vec4<f32>(0.30, 0.78, 0.62, 1.0), vec4<f32>(1.0, 0.85, 0.3, 1.0), is_play);
    return o;
}

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    return i.color;
}
