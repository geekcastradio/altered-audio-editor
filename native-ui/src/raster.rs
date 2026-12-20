// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Draws what egui produced onto a picture, on the processor: no window, no graphics card. It
//! fills the tessellated triangles with the vertex colours and the texture (the font atlas),
//! clipped and blended the way a graphics card would, so the picture can be looked at on any
//! computer and compared with the web interface's picture. Colours are blended in the stored
//! (gamma) space, as egui's own renderers do.

use egui::epaint::{ImageDelta, Primitive};
use egui::{ClippedPrimitive, ImageData, TextureId, TexturesDelta};
use std::collections::HashMap;

/// A texture egui asked for: pixels as premultiplied RGBA.
struct Texture {
    size: [usize; 2],
    rgba: Vec<[u8; 4]>,
}

/// The picture being drawn, as premultiplied RGBA bytes.
pub struct Canvas {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[u8; 4]>,
    textures: HashMap<TextureId, Texture>,
    /// Text coverage is raised to this power: above 1 makes text lighter, as the browser draws it.
    pub text_gamma: f32,
}

impl Canvas {
    pub fn new(width: usize, height: usize, background: [u8; 3]) -> Self {
        Self {
            width,
            height,
            pixels: vec![[background[0], background[1], background[2], 255]; width * height],
            textures: HashMap::new(),
            text_gamma: 1.0,
        }
    }

    /// Takes in the textures egui made or changed.
    pub fn update_textures(&mut self, delta: &TexturesDelta) {
        for (id, deltas) in &delta.set {
            for d in deltas {
                self.set_texture(*id, d);
            }
        }
        for id in &delta.free {
            self.textures.remove(id);
        }
    }

    fn set_texture(&mut self, id: TextureId, d: &ImageDelta) {
        let ImageData::Color(img) = &d.image;
        let [w, h] = img.resolution();
        let px: Vec<[u8; 4]> = img.pixels().iter().map(|c| c.to_array()).collect();
        match (d.pos, self.textures.get_mut(&id)) {
            (Some([x0, y0]), Some(t)) => {
                for y in 0..h {
                    for x in 0..w {
                        t.rgba[(y0 + y) * t.size[0] + x0 + x] = px[y * w + x];
                    }
                }
            }
            _ => {
                self.textures.insert(
                    id,
                    Texture {
                        size: [w, h],
                        rgba: px,
                    },
                );
            }
        }
    }

    /// Draws the tessellated shapes. `ppp` is the number of pixels per egui point.
    pub fn paint(&mut self, prims: &[ClippedPrimitive], ppp: f32) {
        for p in prims {
            let Primitive::Mesh(mesh) = &p.primitive else {
                continue;
            };
            let Some(tex) = self.textures.get(&mesh.texture_id) else {
                continue;
            };
            let clip = [
                (p.clip_rect.min.x * ppp).round().max(0.0) as i64,
                (p.clip_rect.min.y * ppp).round().max(0.0) as i64,
                ((p.clip_rect.max.x * ppp).round() as i64).min(self.width as i64),
                ((p.clip_rect.max.y * ppp).round() as i64).min(self.height as i64),
            ];
            let gamma = if mesh.texture_id == TextureId::default() {
                self.text_gamma
            } else {
                1.0
            };
            for t in 0..mesh.indices.len() / 3 {
                let tri = &mesh.indices[t * 3..t * 3 + 3];
                let v = [
                    &mesh.vertices[tri[0] as usize],
                    &mesh.vertices[tri[1] as usize],
                    &mesh.vertices[tri[2] as usize],
                ];
                fill_triangle(
                    &mut self.pixels,
                    self.width,
                    clip,
                    tex,
                    v.map(|v| (v.pos.x * ppp, v.pos.y * ppp)),
                    v.map(|v| (v.uv.x, v.uv.y)),
                    v.map(|v| v.color.to_array()),
                    gamma,
                );
            }
        }
    }

    /// The picture as straight RGBA bytes, row by row from the top.
    pub fn to_rgba(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.pixels.len() * 4);
        for p in &self.pixels {
            // The background is opaque, so premultiplied and straight agree.
            out.extend_from_slice(p);
        }
        out
    }
}

fn edge(a: (f32, f32), b: (f32, f32), p: (f32, f32)) -> f32 {
    (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
}

fn sample(tex: &Texture, u: f32, v: f32) -> [f32; 4] {
    let (w, h) = (tex.size[0] as f32, tex.size[1] as f32);
    let x = u * w - 0.5;
    let y = v * h - 0.5;
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let at = |xi: f32, yi: f32| {
        let xi = xi.clamp(0.0, w - 1.0) as usize;
        let yi = yi.clamp(0.0, h - 1.0) as usize;
        tex.rgba[yi * tex.size[0] + xi]
    };
    let (a, b, c, d) = (
        at(x0, y0),
        at(x0 + 1.0, y0),
        at(x0, y0 + 1.0),
        at(x0 + 1.0, y0 + 1.0),
    );
    let mut out = [0.0; 4];
    for i in 0..4 {
        let top = a[i] as f32 * (1.0 - fx) + b[i] as f32 * fx;
        let bottom = c[i] as f32 * (1.0 - fx) + d[i] as f32 * fx;
        out[i] = (top * (1.0 - fy) + bottom * fy) / 255.0;
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn fill_triangle(
    pixels: &mut [[u8; 4]],
    width: usize,
    clip: [i64; 4],
    tex: &Texture,
    p: [(f32, f32); 3],
    uv: [(f32, f32); 3],
    col: [[u8; 4]; 3],
    gamma: f32,
) {
    let area = edge(p[0], p[1], p[2]);
    if area == 0.0 {
        return;
    }
    let min_x = (p.iter().map(|q| q.0).fold(f32::MAX, f32::min).floor() as i64).max(clip[0]);
    let max_x = (p.iter().map(|q| q.0).fold(f32::MIN, f32::max).ceil() as i64).min(clip[2]);
    let min_y = (p.iter().map(|q| q.1).fold(f32::MAX, f32::min).floor() as i64).max(clip[1]);
    let max_y = (p.iter().map(|q| q.1).fold(f32::MIN, f32::max).ceil() as i64).min(clip[3]);
    for y in min_y..max_y {
        for x in min_x..max_x {
            let c = (x as f32 + 0.5, y as f32 + 0.5);
            let w0 = edge(p[1], p[2], c) / area;
            let w1 = edge(p[2], p[0], c) / area;
            let w2 = edge(p[0], p[1], c) / area;
            // A pixel exactly on an edge belongs to one of the two triangles that share it.
            let inside = |w: f32, first: bool| w > 0.0 || (w == 0.0 && first);
            if !(inside(w0, true) && inside(w1, true) && inside(w2, false)) {
                continue;
            }
            let u = uv[0].0 * w0 + uv[1].0 * w1 + uv[2].0 * w2;
            let v = uv[0].1 * w0 + uv[1].1 * w1 + uv[2].1 * w2;
            let mut t = sample(tex, u, v);
            if gamma != 1.0 && t[3] > 0.0 {
                let a = t[3].powf(gamma);
                let k = a / t[3];
                for c in t.iter_mut() {
                    *c *= k;
                }
            }
            let mut s = [0.0f32; 4];
            for i in 0..4 {
                let vc =
                    (col[0][i] as f32 * w0 + col[1][i] as f32 * w1 + col[2][i] as f32 * w2) / 255.0;
                s[i] = vc * t[i];
            }
            let dst = &mut pixels[y as usize * width + x as usize];
            let inv = 1.0 - s[3];
            for i in 0..3 {
                dst[i] = ((s[i] + dst[i] as f32 / 255.0 * inv) * 255.0)
                    .round()
                    .clamp(0.0, 255.0) as u8;
            }
            dst[3] = 255;
        }
    }
}
