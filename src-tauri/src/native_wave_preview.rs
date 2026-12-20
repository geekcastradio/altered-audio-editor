// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A picture of what the native Waveform surface draws, made on the processor with no
//! window and no graphics card, so it can be looked at on any computer (a laptop, a build
//! server) and compared by eye or by pixel.
//!
//! `render` follows the fragment shader in `os-surface/src/native_wave.wgsl` step by step,
//! with the same uniforms and the same columns that `native_wave::columns` builds. The shader
//! stays the source of truth: if the two ever differ, fix this file. What this cannot show is
//! anything that depends on the graphics card, its driver or the window system.
//! `encode_png` writes the result as a plain PNG with no new crate.

/// What the shader is given (the same fields as the `Uniforms` block of the surface).
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    /// Pixels across and down.
    pub width: u32,
    pub height: u32,
    pub channels: u32,
    /// Columns that carry audio; pixels to the right of them show no waveform.
    pub cols: u32,
    /// Selection from `sel.0` up to (not including) `sel.1`, in pixel columns.
    pub sel: (f32, f32),
    /// Playhead column, negative for none.
    pub playhead: f32,
    /// Device pixels per page pixel.
    pub scale: f32,
    pub bg: [f32; 4],
    pub wave: [f32; 4],
    pub selc: [f32; 4],
    pub phc: [f32; 4],
    pub grid: [f32; 4],
    /// Level lines as fractions of a lane's half height (negative is unused), up to 8.
    pub levels: Vec<f32>,
    /// Time lines as pixel columns (negative is unused), up to 64.
    pub times: Vec<f32>,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            width: 800,
            height: 200,
            channels: 1,
            cols: 800,
            sel: (0.0, 0.0),
            playhead: -1.0,
            scale: 1.0,
            bg: [0.09, 0.10, 0.12, 1.0],
            wave: [0.36, 0.72, 0.98, 1.0],
            selc: [1.0, 1.0, 1.0, 0.18],
            phc: [1.0, 0.85, 0.2, 1.0],
            grid: [0.55, 0.58, 0.62, 0.5],
            levels: vec![],
            times: vec![],
        }
    }
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] * (1.0 - t) + b[0] * t,
        a[1] * (1.0 - t) + b[1] * t,
        a[2] * (1.0 - t) + b[2] * t,
    ]
}

fn rgb(c: [f32; 4]) -> [f32; 3] {
    [c[0], c[1], c[2]]
}

/// What one pixel becomes. `px` and `py` are whole pixels; the shader reads the pixel centre.
fn pixel(s: &Scene, cols: &[[f32; 2]], px: u32, py: u32) -> [f32; 3] {
    let (x, y) = (px as f32 + 0.5, py as f32 + 0.5);
    let n = s.channels.max(1);
    let lane_h = s.height as f32 / n as f32;
    let ch = ((y / lane_h) as u32).min(n - 1);
    let top = ch as f32 * lane_h;
    let mid = top + lane_h * 0.5;
    let half_h = lane_h * 0.5 - 2.0 * s.scale;
    let mut c = rgb(s.bg);
    if x >= s.sel.0 && x < s.sel.1 {
        c = mix(c, rgb(s.selc), s.selc[3]);
    }
    for &a in s.levels.iter().take(8) {
        if a >= 0.0 {
            let up = (mid - a * half_h).round_ties_even().floor();
            let down = (mid + a * half_h).round_ties_even().floor();
            let row = y.floor();
            if row == up || row == down {
                c = mix(c, rgb(s.grid), s.grid[3] * 0.33);
            }
        }
    }
    for &t in s.times.iter().take(64) {
        if t >= 0.0 && x.floor() == t {
            c = mix(c, rgb(s.grid), s.grid[3] * 0.28);
        }
    }
    if (y - mid).abs() < 0.5 {
        c = mix(c, rgb(s.grid), s.grid[3]);
    }
    if y - top < 1.0 && ch > 0 {
        c = mix(c, rgb(s.grid), s.grid[3]);
    }
    let ci = x as u32;
    if ci < s.cols {
        if let Some(mm) = cols.get((ci * n + ch) as usize) {
            let y_hi = mid - mm[1] * half_h;
            let y_lo = (mid - mm[0] * half_h).max(y_hi + 1.0);
            if y >= y_hi - 0.5 && y <= y_lo + 0.5 {
                c = rgb(s.wave);
            }
        }
    }
    if (x - s.playhead).abs() < 0.75 {
        c = rgb(s.phc);
    }
    c
}

/// The picture as RGBA bytes, row by row from the top. `cols` is what `native_wave::columns`
/// returns: per column and channel a `[min, max]`.
pub fn render(scene: &Scene, cols: &[[f32; 2]]) -> Vec<u8> {
    let mut out = Vec::with_capacity((scene.width * scene.height * 4) as usize);
    for py in 0..scene.height {
        for px in 0..scene.width {
            let c = pixel(scene, cols, px, py);
            for v in c {
                out.push((v.clamp(0.0, 1.0) * 255.0).round() as u8);
            }
            out.push(255);
        }
    }
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &d in data {
        a = (a + u32::from(d)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    let mut tagged = kind.to_vec();
    tagged.extend_from_slice(body);
    out.extend_from_slice(&tagged);
    out.extend_from_slice(&crc32(&tagged).to_be_bytes());
}

/// An RGBA picture as a PNG file. The data is stored without compression, which every viewer
/// reads and which keeps this free of a new dependency; a few hundred kilobytes is expected.
pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let stride = width as usize * 4;
    let mut raw = Vec::with_capacity((stride + 1) * height as usize);
    for row in rgba.chunks(stride).take(height as usize) {
        raw.push(0); // filter: none
        raw.extend_from_slice(row);
    }
    let mut z = vec![0x78, 0x01];
    let mut blocks = raw.chunks(65_535).peekable();
    if blocks.peek().is_none() {
        z.extend_from_slice(&[1, 0, 0, 0xFF, 0xFF]);
    }
    while let Some(b) = blocks.next() {
        z.push(u8::from(blocks.peek().is_none()));
        z.extend_from_slice(&(b.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(b.len() as u16)).to_le_bytes());
        z.extend_from_slice(b);
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut head = Vec::new();
    head.extend_from_slice(&width.to_be_bytes());
    head.extend_from_slice(&height.to_be_bytes());
    head.extend_from_slice(&[8, 6, 0, 0, 0]); // 8 bit, RGBA
    chunk(&mut out, b"IHDR", &head);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(img: &[u8], w: u32, x: u32, y: u32) -> [u8; 3] {
        let i = ((y * w + x) * 4) as usize;
        [img[i], img[i + 1], img[i + 2]]
    }

    fn bytes(c: [f32; 4]) -> [u8; 3] {
        [0, 1, 2].map(|i| (c[i] * 255.0).round() as u8)
    }

    #[test]
    fn centre_line_follows_the_shader_rule() {
        // The shader draws it where a pixel centre is within half a pixel of the middle (strictly).
        // An odd lane height puts the middle on a pixel centre, so the line shows.
        let s = Scene {
            width: 8,
            height: 9,
            cols: 0,
            ..Scene::default()
        };
        let img = render(&s, &[]);
        assert_eq!(at(&img, 8, 0, 0), bytes(s.bg));
        assert_ne!(at(&img, 8, 0, 4), bytes(s.bg));
        // An even height puts the middle between two pixel rows, 0.5 from each centre,
        // and the strict test then draws no line at all. This pins what the shader does today.
        let even = Scene { height: 8, ..s };
        let img = render(&even, &[]);
        assert_eq!(at(&img, 8, 0, 3), bytes(even.bg));
        assert_eq!(at(&img, 8, 0, 4), bytes(even.bg));
    }

    #[test]
    fn a_column_draws_from_its_max_down_to_its_min() {
        let s = Scene {
            width: 4,
            height: 100,
            cols: 4,
            ..Scene::default()
        };
        let cols = vec![[-0.5, 0.5], [0.0, 0.0], [-1.0, 1.0], [0.25, 0.5]];
        let img = render(&s, &cols);
        assert_eq!(at(&img, 4, 0, 30), bytes(s.wave));
        assert_eq!(at(&img, 4, 0, 5), bytes(s.bg));
        assert_eq!(at(&img, 4, 2, 2), bytes(s.wave));
        // A silent column is one pixel thick at the middle.
        assert_eq!(at(&img, 4, 1, 30), bytes(s.bg));
    }

    #[test]
    fn playhead_and_selection_are_drawn() {
        let s = Scene {
            width: 10,
            height: 20,
            cols: 0,
            sel: (2.0, 5.0),
            playhead: 7.5,
            ..Scene::default()
        };
        let img = render(&s, &[]);
        assert_eq!(at(&img, 10, 7, 0), bytes(s.phc));
        assert_ne!(at(&img, 10, 3, 0), bytes(s.bg));
        assert_eq!(at(&img, 10, 5, 0), bytes(s.bg));
    }

    #[test]
    fn two_lanes_are_split_with_a_line() {
        let s = Scene {
            width: 4,
            height: 40,
            channels: 2,
            cols: 0,
            ..Scene::default()
        };
        let img = render(&s, &[]);
        assert_ne!(at(&img, 4, 0, 20), bytes(s.bg));
    }

    #[test]
    fn png_has_the_right_shape() {
        let rgba: Vec<u8> = (0..(5 * 3 * 4)).map(|i| i as u8).collect();
        let png = encode_png(5, 3, &rgba);
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 5);
        assert_eq!(&png[png.len() - 8..png.len() - 4], b"IEND");
        // A known value: the CRC of "IEND" is the fixed AE426082.
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }
}
