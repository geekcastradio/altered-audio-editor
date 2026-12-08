// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// A full-surface picture that moves every frame, so a lag, a gap or a flicker is easy to see:
// dark teal with fixed stripes and a bright bar sweeping across.

struct U {
    t: f32,
    w: f32,
    h: f32,
    _p: f32,
};

@group(0) @binding(0) var<uniform> u: U;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    var p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    return vec4<f32>(p[i], 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    var c = vec3<f32>(0.05, 0.25, 0.30);
    c += vec3<f32>(0.05) * step(0.5, fract(p.x / 32.0));
    let bar = abs(p.x - fract(u.t * 0.25) * u.w) < 3.0;
    if (bar) {
        c = vec3<f32>(1.0, 0.8, 0.2);
    }
    // A thin frame so the exact edges of the surface show against the page.
    let edge = min(min(p.x, u.w - p.x), min(p.y, u.h - p.y));
    if (edge < 2.0) {
        c = vec3<f32>(1.0, 0.2, 0.4);
    }
    return vec4<f32>(c, 1.0);
}
