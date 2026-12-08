// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Toolkit spike: does egui with egui_dock handle what a full Rust interface needs?
//! Menus over a drawn waveform, docking with save and restore, text fields and input
//! methods, a long file list, a dial and a meter, a dialog and a context menu.
//! Not shipped and not part of the app build. Results go to `toolkit-spike.log`.

use eframe::egui::{
    self, Color32, Event, Id, Key, Mesh, Pos2, Rect, Sense, Stroke, Ui, Vec2, WidgetText,
};
use egui_dock::{DockArea, DockState, NodeIndex, Style, TabViewer};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fmt::Write as _;
use std::sync::Arc;
use std::time::{Duration, Instant};

const TOTAL_SECS: f64 = 10_000.0;
const LAYOUT_FILE: &str = "toolkit-spike-layout.json";
const LOG_FILE: &str = "toolkit-spike.log";
const FILE_COUNT: usize = 10_000;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
enum Tab {
    Files,
    Effects,
    Waveform,
    Levels,
    TimeInfo,
    Text,
}

impl Tab {
    fn name(self) -> &'static str {
        match self {
            Tab::Files => "Files",
            Tab::Effects => "Effects",
            Tab::Waveform => "Waveform",
            Tab::Levels => "Levels",
            Tab::TimeInfo => "Time Info",
            Tab::Text => "Text",
        }
    }
}

/// Everything the panels read and change.
struct Shared {
    // Waveform: seconds at the left edge, physical pixels per second, playhead seconds.
    start: f64,
    zoom: f64,
    playhead: f64,
    playing: bool,
    // Dial.
    dial: f64,
    // Text page.
    single: String,
    multi: String,
    events: VecDeque<String>,
    // Files page.
    query: String,
    last_query: String,
    names: Vec<String>,
    lower: Vec<String>,
    matches: Vec<usize>,
    // Dialog.
    dialog_open: bool,
    dlg_name: String,
    dlg_rate: f64,
    dlg_check: bool,
    dlg_choice: usize,
    // Readouts.
    stats_line: String,
    adapter: String,
    ppp: f32,
    clock: f64,
    // Lines for the log, drained each frame.
    notes: Vec<String>,
    // Tabs the user asked to float.
    float_requests: Vec<Tab>,
}

impl Shared {
    fn new() -> Self {
        let kinds = ["voice", "music", "ad", "raw"];
        let names: Vec<String> = (0..FILE_COUNT)
            .map(|i| format!("take_{i:05}_{}.wav", kinds[i % 4]))
            .collect();
        let lower = names.iter().map(|n| n.to_lowercase()).collect();
        let matches = (0..FILE_COUNT).collect();
        Self {
            start: 0.0,
            zoom: 0.1,
            playhead: 0.0,
            playing: false,
            dial: 0.5,
            single: String::new(),
            multi: String::new(),
            events: VecDeque::new(),
            query: String::new(),
            last_query: String::new(),
            names,
            lower,
            matches,
            dialog_open: false,
            dlg_name: "Voice".to_string(),
            dlg_rate: 48_000.0,
            dlg_check: true,
            dlg_choice: 0,
            stats_line: String::new(),
            adapter: String::new(),
            ppp: 1.0,
            clock: 0.0,
            notes: Vec::new(),
            float_requests: Vec::new(),
        }
    }

    fn note(&mut self, line: impl Into<String>) {
        self.notes.push(line.into());
    }
}

struct Viewer<'a> {
    s: &'a mut Shared,
}

impl TabViewer for Viewer<'_> {
    type Tab = Tab;

    fn id(&mut self, tab: &mut Tab) -> Id {
        Id::unique(("tab", *tab))
    }

    fn title(&mut self, tab: &mut Tab) -> WidgetText {
        tab.name().into()
    }

    fn is_closeable(&self, _tab: &Tab) -> bool {
        false
    }

    fn context_menu(&mut self, ui: &mut Ui, tab: &mut Tab, _path: egui_dock::NodePath) {
        if ui.button("Float this panel").clicked() {
            self.s.float_requests.push(*tab);
            ui.close();
        }
    }

    fn ui(&mut self, ui: &mut Ui, tab: &mut Tab) {
        match *tab {
            Tab::Files => files_ui(self.s, ui),
            Tab::Effects => effects_ui(self.s, ui),
            Tab::Waveform => waveform_ui(self.s, ui),
            Tab::Levels => levels_ui(self.s, ui),
            Tab::TimeInfo => time_info_ui(self.s, ui),
            Tab::Text => text_ui(self.s, ui),
        }
    }
}

// ---------------------------------------------------------------- waveform

/// A made-up envelope: the same shape as the window spike's test data.
fn envelope(t: f64) -> f64 {
    let env = 0.35 + 0.35 * (t * 0.05).sin().abs() + 0.2 * (t * 1.7).sin().abs();
    env * (0.6 + 0.4 * (t * 37.0).sin().abs())
}

fn peak(t0: f64, t1: f64) -> f64 {
    let mut v: f64 = 0.0;
    for k in 0..8 {
        let t = t0 + (t1 - t0) * (f64::from(k) + 0.5) / 8.0;
        v = v.max(envelope(t));
    }
    v
}

fn clamp_start(s: &mut Shared, width_px: f64) {
    let visible = width_px / s.zoom;
    s.start = s.start.clamp(0.0, (TOTAL_SECS - visible).max(0.0));
}

fn waveform_ui(s: &mut Shared, ui: &mut Ui) {
    let size = ui.available_size();
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let ppp = ui.ctx().pixels_per_point();
    // Everything below counts physical pixels, so a column is one real pixel at any scale.
    let width_px = f64::from((rect.width() * ppp).floor());
    let min_zoom = width_px / TOTAL_SECS;
    s.zoom = s.zoom.max(min_zoom);

    if resp.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            let at = ui
                .input(|i| i.pointer.hover_pos())
                .map_or(0.0, |p| f64::from((p.x - rect.left()) * ppp));
            let before = s.start + at / s.zoom;
            s.zoom = (s.zoom * (1.0 + f64::from(scroll) * 0.004)).clamp(min_zoom, 20_000.0);
            s.start = before - at / s.zoom;
        }
    }
    if resp.dragged() {
        s.start -= f64::from(resp.drag_delta().x * ppp) / s.zoom;
    }
    if resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            s.playhead = s.start + f64::from((p.x - rect.left()) * ppp) / s.zoom;
            s.note("click moved the playhead");
        }
    }
    clamp_start(s, width_px);

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, Color32::from_rgb(18, 23, 28));
    let mid = rect.center().y;
    let half = rect.height() * 0.4;
    let col_w = 1.0 / ppp;
    let cols = width_px as usize;
    let mut mesh = Mesh::default();
    let color = Color32::from_rgb(77, 199, 158);
    for c in 0..cols {
        let t0 = s.start + c as f64 / s.zoom;
        let t1 = t0 + 1.0 / s.zoom;
        let v = peak(t0, t1) as f32;
        let x = rect.left() + c as f32 * col_w;
        let r = Rect::from_min_max(
            Pos2::new(x, mid - v * half),
            Pos2::new(x + col_w, mid + v * half),
        );
        mesh.add_colored_rect(r, color);
    }
    painter.add(egui::Shape::mesh(mesh));
    let px = (s.playhead - s.start) * s.zoom;
    if px >= 0.0 && px < width_px {
        let x = rect.left() + (px as f32).floor() * col_w;
        painter.line_segment(
            [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
            Stroke::new(col_w.max(1.0), Color32::from_rgb(255, 217, 77)),
        );
    }
}

// ------------------------------------------------------------------ levels

fn levels_ui(s: &mut Shared, ui: &mut Ui) {
    let t = s.clock;
    let l = 0.55 + 0.4 * (t * 3.1).sin();
    let r = 0.5 + 0.45 * (t * 2.3 + 1.0).sin();
    for (name, v) in [("L", l), ("R", r)] {
        ui.horizontal(|ui| {
            ui.label(name);
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width() - 8.0, 16.0), Sense::hover());
            let p = ui.painter_at(rect);
            p.rect_filled(rect, 2.0, Color32::from_rgb(30, 36, 42));
            let w = rect.width() * v.clamp(0.0, 1.0) as f32;
            let fill = Rect::from_min_size(rect.min, Vec2::new(w, rect.height()));
            let col = if v > 0.85 {
                Color32::from_rgb(230, 80, 70)
            } else if v > 0.7 {
                Color32::from_rgb(230, 200, 70)
            } else {
                Color32::from_rgb(77, 199, 158)
            };
            p.rect_filled(fill, 2.0, col);
        });
    }
    ui.label("Both bars move at the frame rate.");
}

// -------------------------------------------------------------- time info

fn time_info_ui(s: &mut Shared, ui: &mut Ui) {
    egui::Grid::new("time_info").num_columns(2).show(ui, |ui| {
        ui.label("Start");
        ui.label(format!("{:.3} s", s.start));
        ui.end_row();
        ui.label("Zoom");
        ui.label(format!("{:.2} px/s", s.zoom));
        ui.end_row();
        ui.label("Playhead");
        ui.label(format!("{:.3} s", s.playhead));
        ui.end_row();
        ui.label("State");
        ui.label(if s.playing { "playing" } else { "stopped" });
        ui.end_row();
        ui.label("Display scale");
        ui.label(format!("{:.2}", s.ppp));
        ui.end_row();
        ui.label("Graphics");
        ui.label(&s.adapter);
        ui.end_row();
    });
    ui.separator();
    ui.label(&s.stats_line);
}

// ------------------------------------------------------------------- files

fn files_ui(s: &mut Shared, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.label("Search");
        ui.text_edit_singleline(&mut s.query);
    });
    if s.query != s.last_query {
        s.last_query = s.query.clone();
        let q = s.query.trim().to_lowercase();
        s.matches = (0..s.lower.len())
            .filter(|&i| s.lower[i].contains(&q))
            .collect();
    }
    ui.label(format!("{} of {} files", s.matches.len(), s.names.len()));
    let row_h = ui.text_style_height(&egui::TextStyle::Body) + 4.0;
    egui::ScrollArea::vertical().auto_shrink(false).show_rows(
        ui,
        row_h,
        s.matches.len(),
        |ui, range| {
            for i in range {
                ui.label(&s.names[s.matches[i]]);
            }
        },
    );
}

// ----------------------------------------------------------------- effects

/// A round dial. Drag up or down; Ctrl for fine steps, Shift for coarse; double-click resets.
fn dial(ui: &mut Ui, value: &mut f64, default: f64) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::click_and_drag());
    if resp.dragged() {
        let mods = ui.input(|i| i.modifiers);
        let step = if mods.ctrl {
            0.0005
        } else if mods.shift {
            0.01
        } else {
            0.004
        };
        *value = (*value - f64::from(resp.drag_delta().y) * step).clamp(0.0, 1.0);
    }
    if resp.double_clicked() {
        *value = default;
    }
    let p = ui.painter_at(rect);
    let c = rect.center();
    let radius = 24.0;
    p.circle_filled(c, radius, Color32::from_rgb(40, 48, 56));
    p.circle_stroke(
        c,
        radius,
        Stroke::new(1.5, Color32::from_rgb(110, 120, 130)),
    );
    let angle = (-135.0 + 270.0 * *value as f32).to_radians();
    let tip = c + Vec2::new(angle.sin(), -angle.cos()) * (radius - 4.0);
    p.line_segment([c, tip], Stroke::new(3.0, Color32::from_rgb(77, 199, 158)));
    resp
}

fn effects_ui(s: &mut Shared, ui: &mut Ui) {
    ui.horizontal(|ui| {
        dial(ui, &mut s.dial, 0.5);
        ui.vertical(|ui| {
            ui.label("Gain");
            ui.label(format!("{:+.1} dB", (s.dial - 0.5) * 48.0));
        });
    });
    ui.label("Drag to turn. Ctrl for fine, Shift for coarse, double-click to reset.");
    ui.separator();
    if ui.button("Open settings dialog").clicked() {
        s.dialog_open = true;
        s.note("dialog opened");
    }
    ui.separator();
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 60.0), Sense::click());
    ui.painter()
        .rect_filled(rect, 4.0, Color32::from_rgb(34, 40, 46));
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "Right-click here",
        egui::FontId::proportional(14.0),
        Color32::from_rgb(190, 200, 210),
    );
    let mut picked: Option<&str> = None;
    resp.context_menu(|ui| {
        for name in ["Cut", "Copy", "Paste"] {
            if ui.button(name).clicked() {
                picked = Some(name);
                ui.close();
            }
        }
        ui.menu_button("More", |ui| {
            if ui.button("Properties").clicked() {
                picked = Some("Properties");
                ui.close();
            }
        });
    });
    if let Some(name) = picked {
        s.note(format!("context menu: {name}"));
    }
}

fn dialog_ui(s: &mut Shared, ctx: &egui::Context) {
    if !s.dialog_open {
        return;
    }
    let modal = egui::Modal::new(Id::unique("settings_dialog")).show(ctx, |ui| {
        ui.heading("Track settings");
        egui::Grid::new("dlg_grid").num_columns(2).show(ui, |ui| {
            ui.label("Name");
            ui.text_edit_singleline(&mut s.dlg_name);
            ui.end_row();
            ui.label("Sample rate");
            ui.add(
                egui::DragValue::new(&mut s.dlg_rate)
                    .range(8000.0..=192_000.0)
                    .speed(100.0),
            );
            ui.end_row();
            ui.label("Mono");
            ui.checkbox(&mut s.dlg_check, "");
            ui.end_row();
            ui.label("Type");
            egui::ComboBox::from_id_salt("dlg_choice")
                .selected_text(["Voice", "Music", "Effects"][s.dlg_choice])
                .show_ui(ui, |ui| {
                    for (i, n) in ["Voice", "Music", "Effects"].iter().enumerate() {
                        ui.selectable_value(&mut s.dlg_choice, i, *n);
                    }
                });
            ui.end_row();
        });
        ui.separator();
        let mut close = false;
        ui.horizontal(|ui| {
            if ui.button("OK").clicked() {
                close = true;
            }
            if ui.button("Cancel").clicked() {
                close = true;
            }
        });
        close
    });
    if modal.inner || modal.should_close() {
        s.dialog_open = false;
        s.note("dialog closed");
    }
}

// -------------------------------------------------------------------- text

fn text_ui(s: &mut Shared, ui: &mut Ui) {
    ui.label("One line");
    ui.text_edit_singleline(&mut s.single);
    ui.label("Many lines");
    ui.add(
        egui::TextEdit::multiline(&mut s.multi)
            .desired_rows(5)
            .desired_width(f32::INFINITY),
    );
    ui.separator();
    ui.label("Text samples (fonts that are on this computer fill in):");
    ui.label("Latin: Voice Chain, naive cafe, Ünïcödé");
    ui.label("Japanese: こんにちは世界 音声編集");
    ui.label("Chinese: 你好世界 音频编辑");
    ui.label("Korean: 안녕하세요 오디오");
    ui.label("Arabic: مرحبا بالعالم");
    ui.label("Hebrew: שלום עולם");
    ui.separator();
    ui.label("Input events (newest last):");
    egui::ScrollArea::vertical()
        .max_height(160.0)
        .stick_to_bottom(true)
        .show(ui, |ui| {
            for e in &s.events {
                ui.monospace(e);
            }
        });
}

fn collect_events(s: &mut Shared, ctx: &egui::Context) {
    let events = ctx.input(|i| i.events.clone());
    for e in events {
        // Text and input method events also go to the log, so a test of an input method
        // leaves a record. Plain key presses stay on screen only.
        let (line, to_log) = match e {
            Event::Ime(ime) => (format!("IME {ime:?}"), true),
            Event::Text(t) => (format!("text {t:?}"), true),
            Event::Key {
                key,
                pressed: true,
                modifiers,
                repeat: false,
                ..
            } => (
                format!(
                    "key {key:?} ctrl={} shift={} alt={}",
                    modifiers.ctrl, modifiers.shift, modifiers.alt
                ),
                false,
            ),
            Event::Copy => ("copy".to_string(), true),
            Event::Cut => ("cut".to_string(), true),
            Event::Paste(t) => (format!("paste {} chars", t.chars().count()), true),
            _ => continue,
        };
        if to_log {
            s.notes.push(format!("input: {line}"));
        }
        if s.events.len() >= 200 {
            s.events.pop_front();
        }
        s.events.push_back(line);
    }
}

// --------------------------------------------------------------------- app

fn default_dock() -> DockState<Tab> {
    let mut dock = DockState::new(vec![Tab::Waveform]);
    let tree = dock.main_surface_mut();
    let [center, files] = tree.split_left(NodeIndex::root(), 0.22, vec![Tab::Files]);
    tree.split_below(files, 0.55, vec![Tab::Effects, Tab::Text]);
    let [_, right] = tree.split_right(center, 0.78, vec![Tab::TimeInfo]);
    tree.split_below(right, 0.5, vec![Tab::Levels]);
    dock
}

/// Fonts for scripts egui does not ship. Whatever is on this computer is added as fallback.
fn load_fonts(ctx: &egui::Context, notes: &mut Vec<String>) {
    let groups: [(&str, &[&str]); 3] = [
        (
            "cjk",
            &[
                "C:\\Windows\\Fonts\\YuGothR.ttc",
                "C:\\Windows\\Fonts\\meiryo.ttc",
                "C:\\Windows\\Fonts\\msyh.ttc",
                "C:\\Windows\\Fonts\\msgothic.ttc",
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            ],
        ),
        ("korean", &["C:\\Windows\\Fonts\\malgun.ttf"]),
        (
            "arabic",
            &[
                "C:\\Windows\\Fonts\\segoeui.ttf",
                "C:\\Windows\\Fonts\\arial.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            ],
        ),
    ];
    let mut fonts = egui::FontDefinitions::default();
    for (name, paths) in groups {
        let found = paths
            .iter()
            .find_map(|p| std::fs::read(p).ok().map(|b| (*p, b)));
        match found {
            Some((path, bytes)) => {
                fonts.font_data.insert(
                    name.to_string(),
                    Arc::new(egui::FontData::from_owned(bytes)),
                );
                for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                    if let Some(list) = fonts.families.get_mut(&family) {
                        list.push(name.to_string());
                    }
                }
                notes.push(format!("font {name}: {path}"));
            }
            None => notes.push(format!("font {name}: none found")),
        }
    }
    ctx.set_fonts(fonts);
}

struct Spike {
    started: Instant,
    dock: DockState<Tab>,
    s: Shared,
    last_frame: Instant,
    times: Vec<f32>,
    seen_first: bool,
    first_logged: bool,
    last_report: Instant,
    last_flush: Instant,
    log: String,
}

impl Spike {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let now = Instant::now();
        let mut s = Shared::new();
        load_fonts(&cc.egui_ctx, &mut s.notes);
        Self {
            started: now,
            dock: default_dock(),
            s,
            last_frame: now,
            times: Vec::new(),
            seen_first: false,
            first_logged: false,
            last_report: now,
            last_flush: now,
            log: String::new(),
        }
    }

    fn line(&mut self, text: &str) {
        let t = self.started.elapsed().as_secs_f64();
        let _ = writeln!(self.log, "{t:9.3}s  {text}");
    }

    fn flush(&mut self) {
        let _ = std::fs::write(LOG_FILE, &self.log);
        self.last_flush = Instant::now();
    }

    fn summary(&self) -> (f32, f32) {
        if self.times.is_empty() {
            return (0.0, 0.0);
        }
        let avg = self.times.iter().sum::<f32>() / self.times.len() as f32;
        let mut v = self.times.clone();
        v.sort_by(|a, b| a.total_cmp(b));
        let from = v.len() - (v.len() / 100).max(1);
        let worst = v[from..].iter().sum::<f32>() / (v.len() - from) as f32;
        (avg, worst)
    }

    fn save_layout(&mut self) {
        match serde_json::to_string_pretty(&self.dock) {
            Ok(text) => match std::fs::write(LAYOUT_FILE, text) {
                Ok(()) => self.s.note("layout saved"),
                Err(e) => self.s.note(format!("layout save failed: {e}")),
            },
            Err(e) => self.s.note(format!("layout save failed: {e}")),
        }
    }

    fn restore_layout(&mut self) {
        match std::fs::read_to_string(LAYOUT_FILE) {
            Ok(text) => match serde_json::from_str::<DockState<Tab>>(&text) {
                Ok(d) => {
                    self.dock = d;
                    self.s.note("layout restored");
                }
                Err(e) => self.s.note(format!("layout restore failed: {e}")),
            },
            Err(e) => self.s.note(format!("layout restore failed: {e}")),
        }
    }

    fn menu(&mut self, ui: &mut Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui.button("New Session").clicked() {
                    self.s.note("menu: New Session");
                    ui.close();
                }
                ui.menu_button("Export", |ui| {
                    for n in ["WAV", "MP3", "FLAC"] {
                        if ui.button(n).clicked() {
                            self.s.note(format!("menu: Export {n}"));
                            ui.close();
                        }
                    }
                });
                if ui.button("Quit").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("Edit", |ui| {
                for n in ["Undo", "Redo", "Cut", "Copy", "Paste"] {
                    if ui.button(n).clicked() {
                        self.s.note(format!("menu: {n}"));
                        ui.close();
                    }
                }
            });
            ui.menu_button("Window", |ui| {
                if ui.button("Save layout").clicked() {
                    self.save_layout();
                    ui.close();
                }
                if ui.button("Restore layout").clicked() {
                    self.restore_layout();
                    ui.close();
                }
                if ui.button("Reset to default layout").clicked() {
                    self.dock = default_dock();
                    self.s.note("layout reset");
                    ui.close();
                }
            });
            ui.menu_button("Help", |ui| {
                if ui.button("About this spike").clicked() {
                    self.s.note("menu: About");
                    ui.close();
                }
            });
        });
    }
}

impl eframe::App for Spike {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f64();
        self.last_frame = now;
        if self.seen_first {
            if self.times.len() >= 240 {
                self.times.remove(0);
            }
            self.times.push(dt as f32 * 1000.0);
        }
        self.seen_first = true;
        self.s.clock += dt.min(0.25);
        self.s.ppp = ctx.pixels_per_point();

        if !self.first_logged {
            self.first_logged = true;
            if let Some(rs) = frame.wgpu_render_state() {
                let info = rs.adapter.get_info();
                self.s.adapter = format!("{} ({:?})", info.name, info.backend);
            }
            let adapter = self.s.adapter.clone();
            let ppp = self.s.ppp;
            self.line(&format!(
                "first frame; graphics: {adapter}; display scale {ppp:.2}"
            ));
        }

        if self.s.playing {
            self.s.playhead += dt.min(0.25);
            if self.s.playhead > TOTAL_SECS {
                self.s.playhead = 0.0;
            }
        }
        if !ctx.egui_wants_keyboard_input() && ctx.input(|i| i.key_pressed(Key::Space)) {
            self.s.playing = !self.s.playing;
            self.s.note(if self.s.playing {
                "space: play"
            } else {
                "space: stop"
            });
        } else if ctx.egui_wants_keyboard_input() && ctx.input(|i| i.key_pressed(Key::Space)) {
            self.s.note("space went to a text field");
        }
        collect_events(&mut self.s, &ctx);

        egui::Panel::top("menu_bar").show(ui, |ui| self.menu(ui));
        egui::CentralPanel::default().show(ui, |ui| {
            let mut viewer = Viewer { s: &mut self.s };
            DockArea::new(&mut self.dock)
                .style(Style::from_egui(ui.style().as_ref()))
                .show_close_buttons(false)
                .show_add_buttons(false)
                .show_inside(ui, &mut viewer);
        });
        dialog_ui(&mut self.s, &ctx);

        for tab in std::mem::take(&mut self.s.float_requests) {
            if let Some(path) = self.dock.find_tab(&tab) {
                self.dock.remove_tab(path);
                self.dock.add_window(vec![tab]);
                self.s.note(format!("floated {}", tab.name()));
            }
        }

        if self.last_report.elapsed() >= Duration::from_millis(500) {
            self.last_report = Instant::now();
            let (avg, worst) = self.summary();
            let text = format!(
                "frame {avg:.2} ms avg, {worst:.2} ms worst 1%  |  {:.1} px/s  |  playhead {:.2}s  |  scale {:.2}",
                self.s.zoom, self.s.playhead, self.s.ppp
            );
            self.s.stats_line = text.clone();
            self.line(&text);
        }
        for n in std::mem::take(&mut self.s.notes) {
            self.line(&n);
        }
        if self.last_flush.elapsed() >= Duration::from_secs(2) {
            self.flush();
        }
        ctx.request_repaint();
    }

    fn on_exit(&mut self) {
        self.line("closed");
        self.flush();
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Altered Audio toolkit spike")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([640.0, 400.0]),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "Altered Audio toolkit spike",
        options,
        Box::new(|cc| Ok(Box::new(Spike::new(cc)))),
    )
}
