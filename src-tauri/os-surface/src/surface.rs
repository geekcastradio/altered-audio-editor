// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The native Waveform surface (Windows).
//!
//! A child window of the main window, with its own graphics-card surface,
//! placed over a box the page reports. The page keeps everything else
//! (toolbar, panels, menus, dialogs). While a menu, dialog or floating panel
//! is open the page hides this surface, because a native child always draws
//! above the page. Mouse and wheel events on the surface go back to the page
//! as client coordinates, so the existing handlers do the editing.
//!
//! It starts on first use and draws only when told to, so it costs nothing
//! while the setting is off. Spike results: `docs/decisions.md`, 2026-12-08.

use std::num::NonZeroIsize;
use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::platform::windows::EventLoopBuilderExtWindows;
use winit::raw_window_handle::{RawWindowHandle, Win32WindowHandle};
use winit::window::{Window, WindowId};

/// What the waveform columns are built from. Positions are source frames of one file; widths are pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnRequest {
    pub source: std::path::PathBuf,
    pub stream: Option<u32>,
    /// Frames of the file under one pixel column.
    pub frames_per_px: f64,
    /// The file frame at the left edge.
    pub scroll: f64,
    /// Columns across the lane area.
    pub width: usize,
    pub channels: usize,
    /// Level zoom, 1 for full scale.
    pub amp: f32,
}

/// What the page asks the surface to draw, in CSS pixels of the lane box.
#[derive(Debug, Clone)]
pub struct Scene {
    pub request: ColumnRequest,
    /// Selection edges and playhead, in pixels from the left of the box (None for none).
    pub selection: Option<(f32, f32)>,
    pub playhead: Option<f32>,
    pub bg: [f32; 4],
    pub wave: [f32; 4],
    pub selection_color: [f32; 4],
    pub playhead_color: [f32; 4],
    pub grid: [f32; 4],
    /// Level lines as fractions of a lane's half height (up to 8), and time lines as pixel columns from the left (up to 64).
    pub level_lines: Vec<f32>,
    pub time_lines: Vec<f32>,
}

/// Builds the waveform columns for a request.
pub type ColumnBuilder = Box<dyn Fn(&ColumnRequest) -> Vec<[f32; 2]> + Send>;

/// What the app gives the surface to work with.
pub struct Host {
    /// The main window's handle (HWND).
    pub parent: isize,
    /// Runs script in the page.
    pub eval: Box<dyn Fn(String) + Send>,
    /// Gives the page the keyboard back.
    pub focus: Box<dyn Fn() + Send>,
    /// Min and max for every column and channel, column-major, as -1..1 times the level zoom.
    pub columns: ColumnBuilder,
}

enum Event {
    Rect([f64; 5]),
    Scene(Box<Scene>),
    Visible(bool),
}

/// Reaches the thread that owns the surface.
pub struct Proxy(EventLoopProxy<Event>);

impl Proxy {
    pub fn rect(&self, x: f64, y: f64, w: f64, h: f64, dpr: f64) {
        let _ = self.0.send_event(Event::Rect([x, y, w, h, dpr]));
    }
    pub fn scene(&self, s: Scene) {
        let _ = self.0.send_event(Event::Scene(Box::new(s)));
    }
    pub fn visible(&self, v: bool) {
        let _ = self.0.send_event(Event::Visible(v));
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    size: [f32; 2],
    channels: f32,
    cols: f32,
    sel: [f32; 2],
    ph: f32,
    scale: f32,
    bg: [f32; 4],
    wave: [f32; 4],
    selc: [f32; 4],
    phc: [f32; 4],
    grid: [f32; 4],
    levels: [[f32; 4]; 2],
    times: [[f32; 4]; 16],
}

/// Packs up to `N` values into vec4 slots, the rest negative (unused).
fn pack<const N: usize>(values: impl Iterator<Item = f32>) -> [[f32; 4]; N] {
    let mut out = [[-1.0f32; 4]; N];
    for (i, v) in values.take(N * 4).enumerate() {
        out[i / 4][i % 4] = v;
    }
    out
}

struct Gpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    uniforms: wgpu::Buffer,
    cols: wgpu::Buffer,
    cols_cap: u64,
    bind: wgpu::BindGroup,
}

impl Gpu {
    fn new(window: Arc<Window>) -> Result<Self, String> {
        let size = window.inner_size();
        let instance = wgpu::Instance::default();
        let surface = instance
            .create_surface(window)
            .map_err(|e| format!("surface: {e}"))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .ok_or("no graphics adapter")?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default(), None))
                .map_err(|e| format!("device: {e}"))?;
        let caps = surface.get_capabilities(&adapter);
        // A plain (not sRGB) format, so the colors the page sends land as they are.
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
        };
        surface.configure(&device, &config);
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let cols_cap = 4096u64;
        let cols = Self::cols_buffer(&device, cols_cap);
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    1,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
            ],
        });
        let bind = Self::bind_group(&device, &layout, &uniforms, &cols);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("waveform"),
            source: wgpu::ShaderSource::Wgsl(include_str!("native_wave.wgsl").into()),
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        Ok(Self {
            surface,
            device,
            queue,
            config,
            pipeline,
            layout,
            uniforms,
            cols,
            cols_cap,
            bind,
        })
    }

    fn cols_buffer(device: &wgpu::Device, bytes: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: bytes,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn bind_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        uniforms: &wgpu::Buffer,
        cols: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: cols.as_entire_binding(),
                },
            ],
        })
    }

    fn resize(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 || (w == self.config.width && h == self.config.height) {
            return;
        }
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
    }

    fn upload_columns(&mut self, cols: &[[f32; 2]]) {
        let bytes = (cols.len().max(1) * 8) as u64;
        if bytes > self.cols_cap {
            self.cols_cap = bytes.next_power_of_two();
            self.cols = Self::cols_buffer(&self.device, self.cols_cap);
            self.bind = Self::bind_group(&self.device, &self.layout, &self.uniforms, &self.cols);
        }
        if !cols.is_empty() {
            self.queue
                .write_buffer(&self.cols, 0, bytemuck::cast_slice(cols));
        }
    }

    /// False when no picture could be drawn (the surface was lost or out of date and has been set
    /// up again), so the caller asks for another turn instead of leaving the box blank.
    fn draw(&mut self, u: &Uniforms) -> bool {
        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(_) => {
                self.surface.configure(&self.device, &self.config);
                return false;
            }
        };
        self.queue
            .write_buffer(&self.uniforms, 0, bytemuck::bytes_of(u));
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit(Some(enc.finish()));
        frame.present();
        true
    }
}

struct Surface {
    window: Arc<Window>,
    gpu: Option<Gpu>,
}

/// How long the box must hold still before the surface is reconfigured.
const SETTLE: Duration = Duration::from_millis(120);

struct App {
    host: Host,
    surf: Option<Surface>,
    /// The latest box from the page (CSS px x, y, w, h, and the page scale), applied once per turn.
    rect: [f64; 5],
    rect_dirty: bool,
    rect_changed_at: Instant,
    visible: bool,
    scene: Option<Scene>,
    scene_dirty: bool,
    /// The columns are out of date and are rebuilt once, when the next picture is drawn.
    rebuild: bool,
    /// Drawings in a row that failed and were asked for again.
    retries: u8,
    cols: Vec<[f32; 2]>,
    /// Columns in `cols` for each channel.
    col_count: usize,
    /// The latest pointer position (page client pixels), and whether the page still has to hear of it.
    moved: Option<(f64, f64)>,
    moved_new: bool,
    mods: u8,
    failed: bool,
}

impl App {
    fn place(&mut self, settle: bool) {
        let Some(s) = &mut self.surf else { return };
        let [x, y, w, h, scale] = self.rect;
        let pw = ((w * scale).round() as u32).max(1);
        let ph = ((h * scale).round() as u32).max(1);
        s.window.set_outer_position(PhysicalPosition::new(
            (x * scale).round() as i32,
            (y * scale).round() as i32,
        ));
        let _ = s.window.request_inner_size(PhysicalSize::new(pw, ph));
        // Reconfiguring the surface is the slow part, so it waits until the box stops moving.
        if settle {
            if let Some(g) = &mut s.gpu {
                g.resize(pw, ph);
            }
        }
    }

    fn apply_visible(&mut self) {
        let want = self.visible && self.scene.is_some();
        if let Some(s) = &self.surf {
            s.window.set_visible(want);
        }
    }

    fn ensure_gpu(&mut self) {
        if self.failed {
            return;
        }
        let Some(s) = &mut self.surf else { return };
        if s.gpu.is_some() {
            return;
        }
        match Gpu::new(s.window.clone()) {
            Ok(g) => s.gpu = Some(g),
            Err(e) => {
                self.failed = true;
                let safe = e.replace(['\\', '\'', '\n'], " ");
                (self.host.eval)(format!(
                    "window.__nativeWaveFailed&&window.__nativeWaveFailed('{safe}')"
                ));
            }
        }
    }

    fn rebuild_columns(&mut self) {
        let Some(sc) = &self.scene else { return };
        // One column for each pixel of the surface, so a scaled display is not stretched.
        let scale = self.rect[4].max(0.25);
        let phys = ColumnRequest {
            frames_per_px: sc.request.frames_per_px / scale,
            width: (sc.request.width as f64 * scale).ceil() as usize,
            ..sc.request.clone()
        };
        self.col_count = phys.width;
        let mut cols = (self.host.columns)(&phys);
        // Always one pair for each column and channel. A short or empty answer (the peaks of a
        // file not built yet) would otherwise leave the last picture's columns in the buffer
        // and draw them as if they were these.
        cols.resize(phys.width * phys.channels.max(1), [0.0, 0.0]);
        self.cols = cols;
    }

    fn draw(&mut self) {
        let Some(sc) = self.scene.clone() else { return };
        if !self.visible {
            return;
        }
        self.ensure_gpu();
        // Many pictures can be asked for between two drawings (the page sends one per scroll
        // step), and reading the peaks for each of them made the surface fall behind. Only the
        // latest one is built.
        if self.rebuild {
            self.rebuild_columns();
            self.rebuild = false;
        }
        let scale = self.rect[4] as f32;
        let cols = std::mem::take(&mut self.cols);
        let Some(s) = &mut self.surf else { return };
        let Some(g) = &mut s.gpu else {
            self.cols = cols;
            return;
        };
        if self.scene_dirty {
            g.upload_columns(&cols);
            self.scene_dirty = false;
        }
        let (sel0, sel1) = sc.selection.unwrap_or((-1.0, -1.0));
        let u = Uniforms {
            size: [g.config.width as f32, g.config.height as f32],
            channels: sc.request.channels as f32,
            cols: self.col_count as f32,
            sel: [sel0 * scale, sel1 * scale],
            ph: sc.playhead.map_or(-10.0, |p| p * scale),
            scale,
            bg: sc.bg,
            wave: sc.wave,
            selc: sc.selection_color,
            phc: sc.playhead_color,
            grid: sc.grid,
            levels: pack::<2>(sc.level_lines.iter().copied().filter(|a| *a >= 0.0)),
            times: pack::<16>(
                sc.time_lines
                    .iter()
                    .map(|x| (x * scale).round())
                    .filter(|x| *x >= 0.0),
            ),
        };
        let drawn = g.draw(&u);
        self.cols = cols;
        if drawn {
            self.retries = 0;
        } else if self.retries < 5 {
            // A few more tries, so a surface that stays lost does not spin.
            self.retries += 1;
            if let Some(s) = &self.surf {
                s.window.request_redraw();
            }
        }
    }

    fn send_input(&self, js: String) {
        (self.host.eval)(format!(
            "window.__nativeWaveInput&&window.__nativeWaveInput({js})"
        ));
    }

    fn client(&self, p: PhysicalPosition<f64>) -> (f64, f64) {
        let s = self.rect[4].max(0.01);
        (self.rect[0] + p.x / s, self.rect[1] + p.y / s)
    }
}

impl ApplicationHandler<Event> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.surf.is_some() {
            return;
        }
        let Some(hwnd) = NonZeroIsize::new(self.host.parent) else {
            self.failed = true;
            return;
        };
        let parent = RawWindowHandle::Win32(Win32WindowHandle::new(hwnd));
        let attrs = Window::default_attributes()
            .with_decorations(false)
            .with_visible(false)
            .with_inner_size(LogicalSize::new(400.0, 300.0));
        // SAFETY: the parent is the main window, which lives as long as the program.
        let attrs = unsafe { attrs.with_parent_window(Some(parent)) };
        match el.create_window(attrs) {
            Ok(w) => {
                self.surf = Some(Surface {
                    window: Arc::new(w),
                    gpu: None,
                })
            }
            Err(_) => self.failed = true,
        }
    }

    fn user_event(&mut self, _el: &ActiveEventLoop, ev: Event) {
        match ev {
            Event::Rect(r) => {
                // Only the latest box is applied, once per turn of the loop.
                if r != self.rect {
                    let rescaled = (r[4] - self.rect[4]).abs() > 1e-6;
                    self.rect = r;
                    if rescaled && self.scene.is_some() {
                        self.rebuild = true;
                        self.scene_dirty = true;
                    }
                    self.rect_dirty = true;
                    self.rect_changed_at = Instant::now();
                }
            }
            Event::Scene(sc) => {
                let same_source = self.scene.as_ref().is_some_and(|o| o.request == sc.request);
                self.scene = Some(*sc);
                if !same_source {
                    self.rebuild = true;
                    self.scene_dirty = true;
                }
                self.apply_visible();
            }
            Event::Visible(v) => {
                self.visible = v;
                self.apply_visible();
            }
        }
        if let Some(s) = &self.surf {
            s.window.request_redraw();
        }
    }

    fn window_event(&mut self, _el: &ActiveEventLoop, _id: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::ModifiersChanged(m) => {
                let st = m.state();
                self.mods = u8::from(st.shift_key())
                    | (u8::from(st.control_key()) << 1)
                    | (u8::from(st.alt_key()) << 2)
                    | (u8::from(st.super_key()) << 3);
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.moved = Some(self.client(position));
                self.moved_new = true;
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let b = match button {
                    MouseButton::Left => 0,
                    MouseButton::Middle => 1,
                    MouseButton::Right => 2,
                    _ => return,
                };
                let kind = if state == ElementState::Pressed {
                    "down"
                } else {
                    "up"
                };
                if let Some((x, y)) = self.moved {
                    self.send_input(format!(
                        "{{k:'{kind}',x:{x:.2},y:{y:.2},b:{b},m:{}}}",
                        self.mods
                    ));
                }
                if state == ElementState::Pressed {
                    // Keys keep going to the page, so shortcuts still work.
                    (self.host.focus)();
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (dx, dy) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => {
                        (f64::from(x) * -40.0, f64::from(y) * -40.0)
                    }
                    MouseScrollDelta::PixelDelta(p) => (-p.x, -p.y),
                };
                if let Some((x, y)) = self.moved {
                    self.send_input(format!(
                        "{{k:'wheel',x:{x:.2},y:{y:.2},dx:{dx:.1},dy:{dy:.1},m:{}}}",
                        self.mods
                    ));
                }
            }
            WindowEvent::RedrawRequested => self.draw(),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let mut redraw = false;
        if self.rect_dirty {
            let settled = self.rect_changed_at.elapsed() >= SETTLE;
            self.place(settled);
            if settled {
                self.rect_dirty = false;
                redraw = true;
            } else {
                // Come back when the box has held still.
                el.set_control_flow(ControlFlow::WaitUntil(self.rect_changed_at + SETTLE));
            }
        } else {
            el.set_control_flow(ControlFlow::Wait);
        }
        if self.moved_new {
            self.moved_new = false;
            if let Some((x, y)) = self.moved {
                if self.visible && self.scene.is_some() {
                    self.send_input(format!(
                        "{{k:'move',x:{x:.2},y:{y:.2},b:0,m:{}}}",
                        self.mods
                    ));
                }
            }
        }
        if redraw {
            if let Some(s) = &self.surf {
                s.window.request_redraw();
            }
        }
    }
}

/// Starts the surface thread and returns the way to reach it.
pub fn start(host: Host) -> Option<Proxy> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("native-wave".into())
        .spawn(move || {
            let built = EventLoop::<Event>::with_user_event()
                .with_any_thread(true)
                .build();
            let Ok(el) = built else {
                let _ = tx.send(None);
                return;
            };
            el.set_control_flow(ControlFlow::Wait);
            let _ = tx.send(Some(el.create_proxy()));
            let mut app = App {
                host,
                surf: None,
                rect: [0.0, 0.0, 400.0, 300.0, 1.0],
                rect_dirty: false,
                rect_changed_at: Instant::now(),
                visible: true,
                scene: None,
                scene_dirty: false,
                rebuild: false,
                retries: 0,
                cols: Vec::new(),
                col_count: 0,
                moved: None,
                moved_new: false,
                mods: 0,
                failed: false,
            };
            let _ = el.run_app(&mut app);
        })
        .ok()?;
    rx.recv().ok().flatten().map(Proxy)
}
