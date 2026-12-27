// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Video pictures colored, turned and shrunk by the graphics card. The decoder's own planes go to
//! the card as they are, less than half the bytes of a picture in colors, and the processor does
//! nothing with them. Off by default (the Video panel has the switch); without a graphics card, or
//! for a picture larger than it takes, the plain way stays.

use altered_os_video::{to_rgb, Planes};
use eframe::egui_wgpu::RenderState;
use eframe::wgpu;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

/// The widest and highest picture the card takes; 0 when there is no card to use.
static MOST: AtomicU32 = AtomicU32::new(0);
/// The person's choice.
static ON: AtomicBool = AtomicBool::new(false);
/// Set to anything, a card that is only a program is used too. For trying this without one.
const SOFTWARE: &str = "AAE_SOFTWARE_GRAPHICS";

/// Every pixel: `size` is how many points are read across and down for one that is shown, the
/// quarter turns, and how much of the color plane the picture covers.
const SHADER: &str = r"
struct Setup {
    red: vec4<f32>,
    green: vec4<f32>,
    blue: vec4<f32>,
    out: vec4<f32>,
    more: vec4<f32>,
}
@group(0) @binding(0) var<uniform> setup: Setup;
@group(0) @binding(1) var light: texture_2d<f32>;
@group(0) @binding(2) var color: texture_2d<f32>;
@group(0) @binding(3) var smooth_one: sampler;

@vertex
fn corner(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(i & 1u) * 4 - 1);
    let y = f32(i32(i >> 1u) * 4 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

fn turned(p: vec2<f32>) -> vec2<f32> {
    let turns = u32(setup.more.x);
    if turns == 1u { return vec2<f32>(p.y, 1.0 - p.x); }
    if turns == 2u { return vec2<f32>(1.0 - p.x, 1.0 - p.y); }
    if turns == 3u { return vec2<f32>(1.0 - p.y, p.x); }
    return p;
}

@fragment
fn pixel(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let nx = u32(setup.out.z);
    let ny = u32(setup.out.w);
    var y = 0.0;
    var c = vec2<f32>(0.0);
    for (var j = 0u; j < ny; j += 1u) {
        for (var i = 0u; i < nx; i += 1u) {
            let inside = vec2<f32>((f32(i) + 0.5) / f32(nx), (f32(j) + 0.5) / f32(ny));
            let p = turned((floor(at.xy) + inside) / setup.out.xy);
            y += textureSampleLevel(light, smooth_one, p, 0.0).r;
            c += textureSampleLevel(color, smooth_one, p * setup.more.yz, 0.0).rg;
        }
    }
    let v = vec4<f32>(vec3<f32>(y, c) / f32(nx * ny) * 255.0, 1.0);
    let rgb = vec3<f32>(dot(setup.red, v), dot(setup.green, v), dot(setup.blue, v)) / 255.0;
    return vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
";

/// The textures for pictures of one size, shown at one size.
struct Sized {
    from: (u32, u32),
    to: (u32, u32),
    light: wgpu::Texture,
    color: wgpu::Texture,
    out: wgpu::Texture,
    group: wgpu::BindGroup,
}

/// What makes a picture on the card.
struct Maker {
    pipeline: wgpu::RenderPipeline,
    setup: wgpu::Buffer,
    smooth: wgpu::Sampler,
    sized: Option<Sized>,
}

fn texture(
    device: &wgpu::Device,
    (width, height): (u32, u32),
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("video"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

/// The size a picture is made at to be shown `wide`: never larger than it is.
fn shown_size(p: &Planes, wide: u32) -> (u32, u32) {
    let (w, h) = match p.turns % 2 {
        1 => (p.height, p.width),
        _ => (p.width, p.height),
    };
    let to = wide.clamp(1, w.max(1));
    (to, ((h * to + w / 2) / w.max(1)).max(1))
}

impl Maker {
    fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("video"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("video"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("corner"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("pixel"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let setup = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("video"),
            size: 80,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let smooth = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            pipeline,
            setup,
            smooth,
            sized: None,
        }
    }

    /// Makes `p` to be shown `wide`. True when it is in a new texture.
    fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &Planes, wide: u32) -> bool {
        use wgpu::{TextureFormat as F, TextureUsages as U};
        let half = (p.width.div_ceil(2), p.height.div_ceil(2));
        let (from, to) = ((p.width, p.height), shown_size(p, wide));
        let fits = |s: &Sized| s.from == from && s.to == to;
        let new = !self.sized.as_ref().is_some_and(fits);
        if new {
            let sent = U::TEXTURE_BINDING | U::COPY_DST;
            let light = texture(device, from, F::R8Unorm, sent);
            let color = texture(device, half, F::Rg8Unorm, sent);
            let made = U::TEXTURE_BINDING | U::RENDER_ATTACHMENT | U::COPY_SRC;
            let out = texture(device, to, F::Rgba8Unorm, made);
            let view = |t: &wgpu::Texture| t.create_view(&Default::default());
            let (a, b) = (view(&light), view(&color));
            let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("video"),
                layout: &self.pipeline.get_bind_group_layout(0),
                entries: &[
                    entry(0, self.setup.as_entire_binding()),
                    entry(1, wgpu::BindingResource::TextureView(&a)),
                    entry(2, wgpu::BindingResource::TextureView(&b)),
                    entry(3, wgpu::BindingResource::Sampler(&self.smooth)),
                ],
            });
            self.sized = Some(Sized {
                from,
                to,
                light,
                color,
                out,
                group,
            });
        }
        let Some(s) = &self.sized else { return new };
        // One point read between two pixels takes in both, so half as many as there are will do.
        let across = match p.turns % 2 {
            1 => (p.height, p.width),
            _ => (p.width, p.height),
        };
        let reads = |from: u32, to: u32| from.div_ceil(to * 2).clamp(1, 8) as f32;
        let m = to_rgb(p.hd, p.full_range);
        let more = [
            p.turns as f32,
            p.width as f32 / (half.0 * 2) as f32,
            p.height as f32 / (half.1 * 2) as f32,
            0.0,
        ];
        let out = [
            to.0 as f32,
            to.1 as f32,
            reads(across.0, to.0),
            reads(across.1, to.1),
        ];
        let all = [m[0], m[1], m[2], out, more];
        let bytes: Vec<u8> = all.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
        queue.write_buffer(&self.setup, 0, &bytes);
        for (to, data, row, size) in [
            (&s.light, &p.y, p.width, from),
            (&s.color, &p.uv, half.0 * 2, half),
        ] {
            queue.write_texture(
                to.as_image_copy(),
                data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
            );
        }
        let view = s.out.create_view(&Default::default());
        let mut run = device.create_command_encoder(&Default::default());
        {
            let mut pass = run.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("video"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &s.group, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([run.finish()]);
        new
    }
}

/// The window's graphics, and the picture on screen.
struct Gpu {
    state: RenderState,
    maker: Maker,
    id: Option<egui::TextureId>,
    now: Option<Arc<Planes>>,
}

thread_local!(static GPU: RefCell<Option<Gpu>> = const { RefCell::new(None) });

/// The window has opened: takes its graphics card, when it has one.
pub fn start(state: Option<&RenderState>) {
    let Some(state) = state else { return };
    let soft = state.adapter.get_info().device_type == wgpu::DeviceType::Cpu;
    if soft && std::env::var_os(SOFTWARE).is_none() {
        return;
    }
    MOST.store(
        state.device.limits().max_texture_dimension_2d,
        Ordering::Relaxed,
    );
    let maker = Maker::new(&state.device);
    let gpu = Gpu {
        state: state.clone(),
        maker,
        id: None,
        now: None,
    };
    GPU.with(|g| *g.borrow_mut() = Some(gpu));
}

/// Whether there is a graphics card to use.
pub fn ready() -> bool {
    MOST.load(Ordering::Relaxed) > 0
}

/// Whether the card takes a picture of this size.
pub fn takes(width: u32, height: u32) -> bool {
    width.max(height) <= MOST.load(Ordering::Relaxed)
}

pub fn choose(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

pub fn chosen() -> bool {
    ON.load(Ordering::Relaxed)
}

/// The picture on screen, `wide` screen pixels across: `new` when there is one, else the last,
/// made again when its size changed.
pub fn show(new: Option<Arc<Planes>>, wide: u32) -> Option<(egui::TextureId, [usize; 2])> {
    GPU.with(|g| {
        let mut g = g.borrow_mut();
        let g = g.as_mut()?;
        let newer = new.is_some();
        g.now = new.or(g.now.take());
        let p = g.now.as_ref()?;
        let to = shown_size(p, wide);
        let same = g.maker.sized.as_ref().is_some_and(|s| s.to == to);
        if newer || !same || g.id.is_none() {
            let (device, queue) = (&g.state.device, &g.state.queue);
            let moved = g.maker.draw(device, queue, p, wide);
            let view = g.maker.sized.as_ref()?.out.create_view(&Default::default());
            let mut all = g.state.renderer.write();
            let smooth = wgpu::FilterMode::Linear;
            match g.id {
                Some(id) if moved => {
                    all.update_egui_texture_from_wgpu_texture(device, &view, smooth, id);
                }
                Some(_) => {}
                None => g.id = Some(all.register_native_texture(device, &view, smooth)),
            }
        }
        Some((g.id?, [to.0 as usize, to.1 as usize]))
    })
}

/// The video was closed, or another opened: its picture goes.
pub fn forget() {
    GPU.with(|g| {
        if let Some(g) = g.borrow_mut().as_mut() {
            g.now = None;
            g.maker.sized = None;
            if let Some(id) = g.id.take() {
                g.state.renderer.write().free_texture(&id);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A card or a stand-in for one; None on a computer with neither.
    fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
        let instance = wgpu::Instance::default();
        let adapter = wait(instance.request_adapter(&Default::default())).ok()?;
        wait(adapter.request_device(&Default::default())).ok()
    }

    fn wait<T>(what: impl std::future::Future<Output = T>) -> T {
        let mut what = std::pin::pin!(what);
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        loop {
            if let std::task::Poll::Ready(v) = what.as_mut().poll(&mut cx) {
                return v;
            }
            std::thread::yield_now();
        }
    }

    fn read(device: &wgpu::Device, queue: &wgpu::Queue, t: &wgpu::Texture) -> Vec<[u8; 4]> {
        let (w, h) = (t.width(), t.height());
        let row = (w * 4).next_multiple_of(256);
        let to = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row * h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut run = device.create_command_encoder(&Default::default());
        run.copy_texture_to_buffer(
            t.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &to,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            t.size(),
        );
        queue.submit([run.finish()]);
        to.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the card");
        let all = to.slice(..).get_mapped_range().expect("the bytes").to_vec();
        let rows = all.chunks(row as usize);
        let px = rows.flat_map(|r| r[..w as usize * 4].as_chunks::<4>().0.to_vec());
        px.collect()
    }

    /// Four flat corners, each its own color, so blending between pixels does not matter inside.
    fn corners(turns: u32, hd: bool, full_range: bool) -> Planes {
        let (width, height) = (64u32, 32u32);
        let part = |x: u32, y: u32, w: u32, h: u32| (x * 2 / w + y * 2 / h * 2) as usize;
        let y = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
        let uv = (0..height / 2).flat_map(|y| (0..width / 2).map(move |x| (x, y)));
        Planes {
            width,
            height,
            y: y.map(|(x, y)| [50u8, 90, 140, 200][part(x, y, width, height)])
                .collect(),
            uv: uv
                .flat_map(|(x, y)| {
                    [[90u8, 160], [170, 110], [128, 128], [100, 140]]
                        [part(x, y, width / 2, height / 2)]
                })
                .collect(),
            hd,
            full_range,
            turns,
        }
    }

    #[test]
    fn the_card_makes_the_colors_the_processor_does_turned_and_shrunk() {
        let Some((device, queue)) = device() else {
            eprintln!("no graphics here: not tried");
            return;
        };
        let mut maker = Maker::new(&device);
        for (hd, full) in [(true, false), (false, false), (true, true), (false, true)] {
            for turns in 0..4 {
                let p = corners(turns, hd, full);
                for wide in [500, 17] {
                    maker.draw(&device, &queue, &p, wide);
                    let out = &maker.sized.as_ref().unwrap().out;
                    let (w, h) = (out.width(), out.height());
                    assert_eq!((w, h), shown_size(&p, wide));
                    let px = read(&device, &queue, out);
                    // The middle of each corner of what is shown, and where it was decoded.
                    for (u, v) in [(0.25f32, 0.25f32), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                        let at = (v * h as f32) as u32 * w + (u * w as f32) as u32;
                        let (x, y) = match turns {
                            0 => (u, v),
                            1 => (v, 1.0 - u),
                            2 => (1.0 - u, 1.0 - v),
                            _ => (1.0 - v, u),
                        };
                        let want = p.rgb((x * 64.0) as u32, (y * 32.0) as u32);
                        let got = px[at as usize];
                        for k in 0..3 {
                            let off = (f32::from(got[k]) - want[k]).abs();
                            assert!(off <= 1.5, "{turns} {wide} {u} {v}: {got:?} {want:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_picture_is_never_made_larger_and_keeps_its_shape() {
        let mut p = corners(0, true, false);
        assert_eq!(shown_size(&p, 1000), (64, 32));
        assert_eq!(shown_size(&p, 32), (32, 16));
        p.turns = 1;
        assert_eq!(shown_size(&p, 1000), (32, 64));
    }
}
