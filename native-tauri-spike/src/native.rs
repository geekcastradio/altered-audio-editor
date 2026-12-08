// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

use std::num::NonZeroIsize;
use std::sync::Arc;
use std::time::{Duration, Instant};

use wgpu::util::DeviceExt;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::platform::windows::EventLoopBuilderExtWindows;
use winit::raw_window_handle::{RawWindowHandle, Win32WindowHandle};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use tauri::WebviewWindow;
use winit::window::{Window, WindowId};

enum UserEvent {
    Page(String),
}

/// Sends the page's messages to the thread that owns the native surface.
pub struct Proxy(EventLoopProxy<UserEvent>);

impl Proxy {
    pub fn send(&self, msg: String) {
        let _ = self.0.send_event(UserEvent::Page(msg));
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    t: f32,
    w: f32,
    h: f32,
    _p: f32,
}

struct Gpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bind: wgpu::BindGroup,
    name: String,
}

impl Gpu {
    fn new(window: Arc<Window>) -> Self {
        let size = window.inner_size();
        let instance = wgpu::Instance::default();
        let surface = instance.create_surface(window).expect("surface");
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .expect("adapter");
        let info = adapter.get_info();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default(), None))
                .expect("device");
        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats[0];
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
        let uniforms = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::bytes_of(&Uniforms {
                t: 0.0,
                w: 1.0,
                h: 1.0,
                _p: 0.0,
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("tint"),
            source: wgpu::ShaderSource::Wgsl(include_str!("tint.wgsl").into()),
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
            name: format!("{} ({:?})", info.name, info.backend),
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

    fn draw(&mut self, t: f32) {
        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(_) => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
        };
        let u = Uniforms {
            t,
            w: self.config.width as f32,
            h: self.config.height as f32,
            _p: 0.0,
        };
        self.queue
            .write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&u));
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
    }
}

struct Surface {
    window: Arc<Window>,
    gpu: Gpu,
}

struct App {
    started: Instant,
    parent: isize,
    view: WebviewWindow,
    surf: Option<Surface>,
    /// Box rectangle from the page, in CSS pixels: x, y, w, h, and the scale the page reports.
    rect: [f64; 4],
    dpr: f64,
    overlays: bool,
    visible: bool,
    log: String,
    frames: u32,
    frame_mark: Instant,
    worst_ms: f32,
    last_frame: Instant,
    typed: u32,
}

impl App {
    fn note(&mut self, line: &str) {
        let s = format!("[{:8.3}] {line}", self.started.elapsed().as_secs_f64());
        self.log.push_str(&s);
        self.log.push('\n');
        // Every line goes to disk at once, so a crash still leaves the log.
        let _ = std::fs::write(log_path(), &self.log);
        let safe = line.replace(['\\', '\'', '\n'], " ");
        let _ = self.view.eval(format!("native('log','{safe}')"));
    }

    /// Puts the native child over the page box. The page sends CSS pixels and its scale.
    fn place_surface(&mut self) {
        let Some(s) = &mut self.surf else {
            return;
        };
        let scale = self.dpr;
        let [x, y, w, h] = self.rect;
        let pw = ((w * scale).round() as u32).max(1);
        let ph = ((h * scale).round() as u32).max(1);
        s.window.set_outer_position(PhysicalPosition::new(
            (x * scale).round() as i32,
            (y * scale).round() as i32,
        ));
        let _ = s.window.request_inner_size(PhysicalSize::new(pw, ph));
        s.gpu.resize(pw, ph);
    }

    fn set_visible(&mut self, v: bool, why: &str) {
        if self.visible == v {
            return;
        }
        self.visible = v;
        if let Some(s) = &self.surf {
            s.window.set_visible(v);
        }
        let msg = if v { "shown" } else { "hidden" };
        let _ = self.view.eval(format!("native('{msg}','{why}')"));
        self.note(&format!("native view {msg} ({why})"));
    }

    fn page(&mut self, msg: &str) {
        if let Some(r) = msg.strip_prefix("rect:") {
            let p: Vec<f64> = r.split(',').filter_map(|v| v.parse().ok()).collect();
            if p.len() >= 6 {
                if (p[4] - self.dpr).abs() > 1e-6 {
                    self.note(&format!("page scale now {:.3} (was {:.3})", p[4], self.dpr));
                }
                self.rect = [p[0], p[1], p[2], p[3]];
                self.dpr = p[4];
                let lag = now_ms() - p[5];
                let t0 = Instant::now();
                self.place_surface();
                let took = t0.elapsed().as_secs_f64() * 1000.0;
                self.note(&format!(
                    "box {:.0},{:.0} {:.0}x{:.0} at {:.2}x; page to surface {lag:.0} ms, placing took {took:.1} ms",
                    p[0], p[1], p[2], p[3], p[4]
                ));
            }
        } else if let Some(r) = msg.strip_prefix("overlay:") {
            let p: Vec<&str> = r.split(',').collect();
            let on = p.first() == Some(&"1");
            let lag = p
                .get(1)
                .and_then(|v| v.parse::<f64>().ok())
                .map_or(0.0, |t| now_ms() - t);
            self.overlays = on;
            self.note(&format!(
                "overlay {} (page to native {lag:.0} ms)",
                if on { "opened" } else { "closed" }
            ));
            self.set_visible(!on, "overlay");
        } else if let Some(r) = msg.strip_prefix("typed:") {
            self.typed += 1;
            self.note(&format!("page input works, length {r}, {} edits", self.typed));
        } else if msg == "report" {
            self.note(&format!(
                "report: frames in last second {}, worst frame {:.1} ms",
                self.frames, self.worst_ms
            ));
        } else if msg == "ready" {
            self.note("page ready");
            self.place_surface();
        }
    }
}

/// The log sits next to the program, so it is easy to find. Falls back to the temp folder.
fn log_path() -> std::path::PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("aae-tauri-spike-log.txt")))
        .unwrap_or_else(|| std::env::temp_dir().join("aae-tauri-spike-log.txt"))
}

fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.surf.is_some() {
            return;
        }
        let Some(hwnd) = NonZeroIsize::new(self.parent) else {
            self.note("no parent window handle");
            return;
        };
        let parent = RawWindowHandle::Win32(Win32WindowHandle::new(hwnd));
        let attrs = Window::default_attributes()
            .with_decorations(false)
            .with_inner_size(LogicalSize::new(400.0, 300.0));
        // SAFETY: the parent is the Tauri main window, which lives as long as the program.
        let attrs = unsafe { attrs.with_parent_window(Some(parent)) };
        match el.create_window(attrs) {
            Ok(w) => {
                let window = Arc::new(w);
                let gpu = Gpu::new(window.clone());
                self.note(&format!("native child surface ready: {}", gpu.name));
                self.surf = Some(Surface { window, gpu });
            }
            Err(e) => self.note(&format!("native child window FAILED: {e}")),
        }
        self.place_surface();
    }

    fn user_event(&mut self, _el: &ActiveEventLoop, ev: UserEvent) {
        let UserEvent::Page(msg) = ev;
        self.page(&msg);
    }

    fn window_event(&mut self, _el: &ActiveEventLoop, _id: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::Focused(f) => self.note(&format!("surface focus {f}")),
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state.is_pressed() && !event.repeat {
                    self.note(&format!("surface key: {:?}", event.logical_key));
                }
            }
            WindowEvent::MouseInput { state, .. } => {
                if state.is_pressed() {
                    self.note("surface got a click");
                }
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let ms = now.duration_since(self.last_frame).as_secs_f32() * 1000.0;
                self.last_frame = now;
                if self.visible && ms < 5000.0 {
                    self.worst_ms = self.worst_ms.max(ms);
                    if ms > 100.0 {
                        self.note(&format!("frame stall {ms:.0} ms"));
                    }
                }
                if self.visible {
                    self.frames += 1;
                }
                if self.frame_mark.elapsed() >= Duration::from_secs(1) {
                    let line = format!(
                        "surface {} frames/s, worst {:.1} ms, {}",
                        self.frames,
                        self.worst_ms,
                        if self.visible { "visible" } else { "hidden" }
                    );
                    if self.visible {
                        self.note(&line);
                    }
                    let _ = self.view.eval(format!("native('status','{line}')"));
                    self.frames = 0;
                    self.worst_ms = 0.0;
                    self.frame_mark = Instant::now();
                }
                let t = self.started.elapsed().as_secs_f32();
                if let Some(s) = &mut self.surf {
                    s.gpu.draw(t);
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _el: &ActiveEventLoop) {
        if let Some(s) = &self.surf {
            s.window.request_redraw();
        }
    }
}

/// Starts the native surface on a thread of its own and returns the way to reach it.
pub fn start(view: WebviewWindow) -> Proxy {
    let parent = view.hwnd().map_or(0, |h| h.0 as isize);
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        std::panic::set_hook(Box::new(|info| {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(log_path())
            {
                let _ = writeln!(f, "PANIC: {info}");
            }
        }));
        let el = EventLoop::<UserEvent>::with_user_event()
            .with_any_thread(true)
            .build()
            .expect("event loop");
        el.set_control_flow(ControlFlow::Poll);
        let _ = tx.send(el.create_proxy());
        let now = Instant::now();
        let mut app = App {
            started: now,
            parent,
            view,
            surf: None,
            rect: [0.0, 0.0, 400.0, 300.0],
            dpr: 1.0,
            overlays: false,
            visible: true,
            log: String::new(),
            frames: 0,
            frame_mark: now,
            worst_ms: 0.0,
            last_frame: now,
            typed: 0,
        };
        app.note("started inside the Tauri window");
        let _ = el.run_app(&mut app);
    });
    Proxy(rx.recv().expect("event loop proxy"))
}
