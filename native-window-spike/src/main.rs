// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Step 2 spike of the native rendering plan (docs/native-rendering-plan.md).
//!
//! A winit window with a wgpu surface that draws a three-hour synthetic waveform on the GPU, and
//! (on Windows) a transparent child web view over its top strip. It answers four questions:
//! is scrolling and zooming instant, does the child web view sit and resize cleanly, do mouse and
//! keyboard reach the right place, and can the web view be transparent over the surface.
//! It plays no sound and reads no files. It writes `window-spike.log` beside where it runs.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::{Duration, Instant};

use wgpu::util::DeviceExt;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

#[cfg(windows)]
mod shell;

/// Samples per peak block, and blocks: 256 x 2,000,000 is about three hours at 48 kHz.
const BLOCK: f64 = 256.0;
const BLOCKS: usize = 2_000_000;
const RATE: f64 = 48_000.0;
/// Height of the web view strip, in logical pixels.
pub const STRIP: f64 = 64.0;

/// Messages from the web view to the window.
#[derive(Debug)]
pub enum UserEvent {
    /// A message posted by the page (a button or the typed text).
    Page(String),
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    start: f32,
    per_px: f32,
    width: f32,
    height: f32,
    playhead_px: f32,
    blocks: f32,
    _a: f32,
    _b: f32,
}

struct Gpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bind: wgpu::BindGroup,
    adapter_name: String,
    backend: String,
}

fn make_peaks() -> Vec<[f32; 2]> {
    (0..BLOCKS)
        .map(|i| {
            let t = i as f64 * BLOCK / RATE;
            let env = 0.35 + 0.35 * (t * 0.05).sin().abs() + 0.2 * (t * 1.7).sin().abs();
            let v = (env * (0.6 + 0.4 * (t * 37.0).sin().abs())) as f32;
            [-v, v]
        })
        .collect()
}

impl Gpu {
    fn new(window: Arc<Window>, peaks: &[[f32; 2]]) -> Self {
        let size = window.inner_size();
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let surface = instance
            .create_surface(window)
            .expect("the window surface could not be created");
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .expect("no graphics adapter was found");
        let info = adapter.get_info();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default(), None))
                .expect("the graphics device could not be opened");

        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats[0];
        // A window that lets what is behind it show through, for the transparent web view test.
        let alpha = caps.alpha_modes[0];
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: alpha,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let peak_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("peaks"),
            contents: bytemuck::cast_slice(peaks),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: peak_buf.as_entire_binding(),
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("wave"),
            source: wgpu::ShaderSource::Wgsl(include_str!("wave.wgsl").into()),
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
        Self {
            surface,
            device,
            queue,
            config,
            pipeline,
            uniforms,
            bind,
            adapter_name: info.name,
            backend: format!("{:?}", info.backend),
        }
    }

    fn resize(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 {
            return;
        }
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
    }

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
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.07,
                            g: 0.09,
                            b: 0.11,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.draw(0..6, 0..self.config.width);
        }
        self.queue.submit(Some(enc.finish()));
        frame.present();
        true
    }
}

/// Frame times over the last 240 frames.
struct Stats {
    times: Vec<f32>,
    last: Instant,
    /// The first frame waits for the graphics card and the web view, so it is not counted.
    seen_first: bool,
}

impl Stats {
    fn tick(&mut self) {
        let now = Instant::now();
        let ms = now.duration_since(self.last).as_secs_f32() * 1000.0;
        self.last = now;
        if !self.seen_first {
            self.seen_first = true;
            return;
        }
        if self.times.len() >= 240 {
            self.times.remove(0);
        }
        self.times.push(ms);
    }

    /// Average and worst 1% of the frame interval, in milliseconds.
    fn summary(&self) -> (f32, f32) {
        if self.times.is_empty() {
            return (0.0, 0.0);
        }
        let avg = self.times.iter().sum::<f32>() / self.times.len() as f32;
        let mut s = self.times.clone();
        s.sort_by(|a, b| a.total_cmp(b));
        let from = s.len() - (s.len() / 100).max(1);
        let worst = s[from..].iter().sum::<f32>() / (s.len() - from) as f32;
        (avg, worst)
    }
}

struct App {
    started: Instant,
    peaks: Vec<[f32; 2]>,
    window: Option<Arc<Window>>,
    gpu: Option<Gpu>,
    #[cfg(windows)]
    shell: Option<shell::Shell>,
    #[cfg_attr(not(windows), allow(dead_code))]
    proxy: EventLoopProxy<UserEvent>,
    stats: Stats,
    log: String,
    last_flush: Instant,
    last_report: Instant,
    /// Seconds at the left edge and pixels per second.
    start: f64,
    zoom: f64,
    playhead: f64,
    playing: bool,
    dragging: bool,
    /// Where the left button went down, and whether the mouse has moved far enough since
    /// to count as a drag. A click without a drag moves the playhead; a drag scrolls.
    press_x: f64,
    moved: bool,
    frame_start: Instant,
    mouse: PhysicalPosition<f64>,
    first_frame_logged: bool,
    stalled: bool,
}

impl App {
    fn note(&mut self, line: &str) {
        let t = self.started.elapsed().as_secs_f64();
        let _ = writeln!(self.log, "{t:9.3}s  {line}");
    }

    fn flush_log(&mut self) {
        let _ = std::fs::write("window-spike.log", &self.log);
        self.last_flush = Instant::now();
    }

    fn total_secs() -> f64 {
        BLOCKS as f64 * BLOCK / RATE
    }

    fn view_width_px(&self) -> f64 {
        self.gpu.as_ref().map_or(1.0, |g| f64::from(g.config.width))
    }

    fn zoom_full(&mut self) {
        self.start = 0.0;
        self.zoom = self.view_width_px() / Self::total_secs();
    }

    fn zoom_at(&mut self, factor: f64, at_px: f64) {
        let before = self.start + at_px / self.zoom;
        self.zoom = (self.zoom * factor).clamp(self.min_zoom(), 20_000.0);
        self.start = before - at_px / self.zoom;
        self.clamp_start();
    }

    /// The smallest zoom shows the whole file across the window and no further, so the
    /// waveform never shrinks away from the right edge.
    fn min_zoom(&self) -> f64 {
        self.view_width_px() / Self::total_secs()
    }

    /// Keeps the left edge inside the file and the right edge from running past its end.
    fn clamp_start(&mut self) {
        let visible = self.view_width_px() / self.zoom;
        let last = (Self::total_secs() - visible).max(0.0);
        self.start = self.start.clamp(0.0, last);
    }

    fn uniforms(&self) -> Uniforms {
        let (w, h) = self.gpu.as_ref().map_or((1.0, 1.0), |g| {
            (g.config.width as f32, g.config.height as f32)
        });
        let secs_per_block = BLOCK / RATE;
        let playhead_px = ((self.playhead - self.start) * self.zoom) as f32;
        Uniforms {
            start: (self.start / secs_per_block) as f32,
            per_px: (1.0 / self.zoom / secs_per_block) as f32,
            width: w,
            height: h,
            playhead_px: if (0.0..w).contains(&playhead_px) {
                playhead_px.floor()
            } else {
                -1.0
            },
            blocks: BLOCKS as f32,
            _a: 0.0,
            _b: 0.0,
        }
    }

    fn report(&mut self) {
        let (avg, worst) = self.stats.summary();
        let line = format!(
            "frame {avg:.2} ms avg, {worst:.2} ms worst 1%  |  {:.1} px/s  |  playhead {:.2}s",
            self.zoom, self.playhead
        );
        self.note(&line);
        #[cfg(windows)]
        if let Some(s) = &self.shell {
            s.show_stats(&line);
        }
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Altered Audio window spike")
            .with_inner_size(LogicalSize::new(1280.0, 800.0));
        let window = Arc::new(el.create_window(attrs).expect("window"));
        self.note("window created");
        let gpu = Gpu::new(window.clone(), &self.peaks);
        let line = format!("graphics ready: {} ({})", gpu.adapter_name, gpu.backend);
        self.gpu = Some(gpu);
        self.window = Some(window.clone());
        self.note(&line);
        #[cfg(windows)]
        {
            match shell::Shell::new(&window, self.proxy.clone()) {
                Ok(s) => {
                    self.shell = Some(s);
                    self.note("child web view ready");
                }
                Err(e) => self.note(&format!("child web view FAILED: {e}")),
            }
        }
        #[cfg(not(windows))]
        self.note("child web view skipped (Windows only in this spike)");
        self.zoom_full();
        window.request_redraw();
    }

    fn user_event(&mut self, _el: &ActiveEventLoop, ev: UserEvent) {
        let UserEvent::Page(msg) = ev;
        self.note(&format!("page message: {msg}"));
        match msg.as_str() {
            "zoom-full" => self.zoom_full(),
            "zoom-in" => {
                let c = self.view_width_px() / 2.0;
                self.zoom_at(1.5, c);
            }
            "zoom-out" => {
                let c = self.view_width_px() / 2.0;
                self.zoom_at(1.0 / 1.5, c);
            }
            "play" => self.playing = !self.playing,
            _ => {}
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::CloseRequested => {
                self.note("closed");
                self.flush_log();
                el.exit();
            }
            WindowEvent::Resized(size) => {
                if let Some(g) = &mut self.gpu {
                    g.resize(size.width, size.height);
                }
                #[cfg(windows)]
                if let (Some(s), Some(w)) = (&self.shell, &self.window) {
                    s.resize(w);
                }
                self.zoom = self.zoom.max(self.min_zoom());
                self.clamp_start();
                self.note(&format!("resized {}x{}", size.width, size.height));
            }
            WindowEvent::CursorMoved { position, .. } => {
                if self.dragging {
                    if (position.x - self.press_x).abs() > 4.0 {
                        self.moved = true;
                    }
                    let dx = position.x - self.mouse.x;
                    self.start -= dx / self.zoom;
                    self.clamp_start();
                }
                self.mouse = position;
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if button == MouseButton::Left {
                    if state == ElementState::Pressed {
                        self.dragging = true;
                        self.press_x = self.mouse.x;
                        self.moved = false;
                    } else {
                        if self.dragging && !self.moved {
                            self.playhead = self.start + self.mouse.x / self.zoom;
                            self.note("surface click moved the playhead");
                        }
                        self.dragging = false;
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => f64::from(y) * 40.0,
                    MouseScrollDelta::PixelDelta(p) => p.y,
                };
                let at = self.mouse.x;
                self.zoom_at(1.0 + y * 0.004, at);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed && !event.repeat {
                    self.note(&format!("surface key: {:?}", event.logical_key));
                    match event.logical_key {
                        Key::Named(NamedKey::Space) => self.playing = !self.playing,
                        Key::Named(NamedKey::Home) => self.start = 0.0,
                        Key::Character(ref c) if c == "0" => self.zoom_full(),
                        _ => {}
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                // Time since the last frame began. Measuring from the end of the last draw
                // left out the wait for the screen, so the playhead ran far too slowly.
                let frame_now = Instant::now();
                let dt = frame_now
                    .duration_since(self.frame_start)
                    .as_secs_f64()
                    .min(0.25);
                self.frame_start = frame_now;
                if self.playing {
                    self.playhead += dt;
                    if self.playhead > Self::total_secs() {
                        self.playhead = 0.0;
                    }
                }
                let u = self.uniforms();
                let t0 = Instant::now();
                let drawn = self.gpu.as_mut().is_some_and(|g| g.draw(&u));
                let cpu = t0.elapsed().as_secs_f32() * 1000.0;
                self.stats.tick();
                if drawn && !self.first_frame_logged {
                    self.first_frame_logged = true;
                    self.note(&format!(
                        "first frame drawn ({cpu:.2} ms to record and present)"
                    ));
                }
                if self.last_report.elapsed() >= Duration::from_millis(500) {
                    self.last_report = Instant::now();
                    self.report();
                }
                if self.last_flush.elapsed() >= Duration::from_secs(2) {
                    self.flush_log();
                }
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            _ => {}
        }
    }

    /// Asks for a frame every time the event loop goes idle. Asking only at the end of a
    /// frame let one lost redraw event stop drawing for good while the web view kept
    /// working. This also logs when drawing had stopped, so a stall shows up in the log.
    fn about_to_wait(&mut self, _el: &ActiveEventLoop) {
        if self.window.is_none() {
            return;
        }
        if self.stats.last.elapsed() > Duration::from_millis(500) {
            if !self.stalled {
                self.stalled = true;
                self.note("no frame for half a second, asking again");
            }
        } else if self.stalled {
            self.stalled = false;
            self.note("frames running again");
        }
        if self.last_flush.elapsed() >= Duration::from_secs(2) {
            self.flush_log();
        }
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}

fn main() {
    let t0 = Instant::now();
    let el = EventLoop::<UserEvent>::with_user_event()
        .build()
        .expect("event loop");
    el.set_control_flow(ControlFlow::Poll);
    let proxy = el.create_proxy();
    let peaks = make_peaks();
    let now = Instant::now();
    let mut app = App {
        started: t0,
        peaks,
        window: None,
        gpu: None,
        #[cfg(windows)]
        shell: None,
        proxy,
        stats: Stats {
            times: Vec::new(),
            last: now,
            seen_first: false,
        },
        log: String::new(),
        last_flush: now,
        last_report: now,
        start: 0.0,
        zoom: 40.0,
        playhead: 0.0,
        playing: false,
        dragging: false,
        press_x: 0.0,
        moved: false,
        frame_start: now,
        mouse: PhysicalPosition::new(0.0, 0.0),
        first_frame_logged: false,
        stalled: false,
    };
    app.note("started, peaks built");
    el.run_app(&mut app).expect("event loop ended badly");
}
