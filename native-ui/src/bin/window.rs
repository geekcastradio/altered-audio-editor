// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The native interface in a window: the same drawing as the pictures, live. Built with
//! `--features window`. It is a preview of the native interface for checking panels on a real
//! screen. Click a track header or a clip to select it, click the ruler to move the playhead.
//! `--file <audio file>` opens a file in the Waveform editor and `--session <file.altaudio>` opens a
//! session file in the Multitrack view, both read with the app's own decoder. It plays no sound yet.
//!
//! Keys: `W` shows the Waveform editor, `M` the Multitrack editor, `X` the Mixer, `E` the empty workspace, `Esc` closes the window.

use aae_native_ui::{keys, media, model, shell, shell::Scene, shell::View, sound, theme};

/// The system's sound output, when this build has sound and the machine has an output.
#[cfg(feature = "sound")]
fn open_sound() -> Option<Box<dyn sound::Sink>> {
    match aae_native_ui::device::Output::open() {
        Ok(o) => Some(Box::new(o)),
        Err(e) => {
            eprintln!("No sound: {e}");
            None
        }
    }
}

/// The system's sound input, when this build has sound.
#[cfg(feature = "sound")]
fn open_input() -> Option<Box<dyn sound::Recorder>> {
    Some(Box::new(aae_native_ui::device::Input::new()))
}

#[cfg(not(feature = "sound"))]
fn open_input() -> Option<Box<dyn sound::Recorder>> {
    None
}

#[cfg(not(feature = "sound"))]
fn open_sound() -> Option<Box<dyn sound::Sink>> {
    None
}

/// Writes the edited audio as a 32-bit float stereo WAV file.
fn write_wav(req: &shell::ExportRequest) -> Result<(), String> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: req.rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut w = hound::WavWriter::create(&req.path, spec).map_err(|e| e.to_string())?;
    for s in req.pcm.iter() {
        w.write_sample(*s).map_err(|e| e.to_string())?;
    }
    w.finalize().map_err(|e| e.to_string())
}

/// Decodes a file's audio at the sound output's rate and keeps it with the opened file, so the
/// transport can play it. Without a sound output nothing is decoded.
fn load_sound(
    view: &mut View,
    wave: &std::sync::Arc<aae_native_ui::waveform::WaveData>,
    path: &std::path::Path,
    opened: bool,
) {
    let Some(rate) = view.sink.as_ref().map(|s| s.rate()) else {
        return;
    };
    match sound::decode(path, rate) {
        Ok(pcm) => {
            if opened {
                view.open_audio(wave, pcm, rate);
            } else {
                view.set_pcm(wave, pcm);
            }
        }
        Err(e) => eprintln!("Could not play {}: {e}", path.display()),
    }
}

struct App {
    view: View,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let (size_now, pos_now) = (
            ctx.content_rect().size(),
            ctx.input(|i| i.pointer.hover_pos()),
        );
        let scroll = ctx.input(|i| i.smooth_scroll_delta.y);
        if let Some(at) = pos_now {
            self.view.wheel(size_now.x, size_now.y, at, scroll);
        }
        for (key, what) in [
            (egui::Key::Equals, shell::WaveKey::ZoomIn),
            (egui::Key::Plus, shell::WaveKey::ZoomIn),
            (egui::Key::Minus, shell::WaveKey::ZoomOut),
            (egui::Key::ArrowLeft, shell::WaveKey::Left),
            (egui::Key::ArrowRight, shell::WaveKey::Right),
            (egui::Key::Home, shell::WaveKey::Start),
            (egui::Key::End, shell::WaveKey::End),
        ] {
            if ctx.input(|i| i.key_pressed(key)) {
                self.view.wave_key(size_now.x, size_now.y, what);
            }
        }
        let events = ctx.input(|i| i.events.clone());
        for ev in events {
            if let egui::Event::Text(t) = &ev {
                self.view.type_text(t);
            }
            if let egui::Event::Key {
                key: egui::Key::Backspace,
                pressed: true,
                ..
            } = &ev
            {
                self.view.backspace();
            }
            if self.view.dialog.is_some() {
                continue;
            }
            if let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                repeat: false,
                ..
            } = ev
            {
                if key == egui::Key::Escape {
                    continue;
                }
                if let Some(name) = keys::key_name(key) {
                    let press = keys::Press {
                        ctrl: modifiers.ctrl || modifiers.command,
                        alt: modifiers.alt,
                        shift: modifiers.shift,
                        key: name.clone(),
                    };
                    if (modifiers.ctrl || modifiers.command) && !modifiers.alt {
                        match (name.as_str(), modifiers.shift) {
                            ("Z", false) => {
                                self.view.undo();
                            }
                            ("Y", false) | ("Z", true) => {
                                self.view.redo();
                            }
                            ("S", false) if self.view.scene != Scene::Waveform => {
                                self.view.save_session();
                            }
                            ("X", false) => {
                                self.view.cut_selection();
                            }
                            ("C", false) => {
                                self.view.copy_selection();
                            }
                            ("V", false) => {
                                self.view.paste_at_playhead();
                            }
                            _ => {}
                        }
                    }
                    if name == "Delete" && !modifiers.any() {
                        self.view.delete_selected();
                    }
                    // Shortcut text puts a plain letter in capitals and Shift in front of a symbol.
                    self.view.key_pressed(&press, size_now.x, size_now.y);
                    if name == "Space" && !modifiers.any() {
                        self.view.press(shell::Transport::Play);
                    }
                }
            }
        }
        if let Some((path, text)) = self.view.session_save.take() {
            self.view.chosen = Some(match std::fs::write(&path, text) {
                Ok(()) => format!("Saved {}", path.display()),
                Err(e) => format!("Could not save {}: {e}", path.display()),
            });
        }
        if let Some(req) = self.view.export.take() {
            self.view.chosen = Some(match write_wav(&req) {
                Ok(()) => format!("Saved {}", req.path.display()),
                Err(e) => format!("Could not save {}: {e}", req.path.display()),
            });
        }
        let dt = ctx.input(|i| i.stable_dt);
        self.view.tick(dt);
        if self.view.playing {
            ctx.request_repaint();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.view.dialog.is_some() || self.view.open.is_some() || self.view.context.is_some()
            {
                self.view.dialog = None;
                self.view.open = None;
                self.view.context = None;
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        let size = ctx.content_rect().size();
        self.view.size = (size.x, size.y);
        if let Some(at) = ctx.input(|i| i.pointer.hover_pos()) {
            self.view.pointer_moved(at);
        }
        if ctx.input(|i| i.pointer.secondary_pressed()) {
            if let Some(at) = ctx.input(|i| i.pointer.interact_pos()) {
                self.view.right_click(size.x, size.y, at);
            }
        }
        if ctx.input(|i| i.pointer.primary_down()) {
            if let Some(at) = ctx.input(|i| i.pointer.interact_pos()) {
                self.view.pointer_dragged(size.x, size.y, at);
            }
        }
        if ctx.input(|i| i.pointer.primary_released()) {
            self.view.released();
        }
        let dropped: Vec<std::path::PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        let at = ctx.input(|i| i.pointer.latest_pos());
        for path in dropped {
            let size = ctx.content_rect().size();
            let over_tracks = self.view.scene == Scene::Multitrack
                && !path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("altaudio"));
            match (over_tracks, at) {
                (true, Some(at)) => drop_on_tracks(&mut self.view, &path, size.x, size.y, at),
                _ => open_by_kind(&mut self.view, &path),
            }
        }
        if std::mem::take(&mut self.view.want_open) {
            match pick_file() {
                Some(path) => open_by_kind(&mut self.view, &path),
                None => self.view.chosen = Some("No file picked".into()),
            }
        }
        if ctx.input(|i| {
            i.pointer
                .button_double_clicked(egui::PointerButton::Primary)
        }) {
            if let Some(at) = ctx.input(|i| i.pointer.interact_pos()) {
                self.view.double_click(size.x, size.y, at);
            }
        }
        if ctx.input(|i| i.pointer.primary_pressed()) {
            if let Some(at) = ctx.input(|i| i.pointer.interact_pos()) {
                self.view.click(size.x, size.y, at);
            }
        }
        shell::draw_view(&ctx, size.x, size.y, &self.view);
    }
}

/// Opens an audio file in the Waveform editor, with its sound.
fn open_audio_file(view: &mut View, path: &std::path::Path) {
    match media::wave_data(path) {
        Ok(d) => {
            view.add_file(d);
            let wave = view.wave.clone();
            load_sound(view, &wave, path, true);
        }
        Err(e) => {
            eprintln!("Could not open the file: {e}");
            view.chosen = Some(format!("Could not open {}: {e}", path.display()));
        }
    }
}

/// An audio file dropped on the Multitrack editor: a clip on the track under the pointer.
fn drop_on_tracks(view: &mut View, path: &std::path::Path, w: f32, h: f32, at: egui::Pos2) {
    let wave = match media::wave_data(path) {
        Ok(d) => d,
        Err(e) => {
            view.chosen = Some(format!("Could not open {}: {e}", path.display()));
            return;
        }
    };
    let pcm = view
        .sink
        .as_ref()
        .map(|s| s.rate())
        .and_then(|rate| sound::decode(path, rate).ok().map(|p| (p, rate)));
    view.drop_audio(w, h, at, wave, pcm);
}

/// Opens what the file is: a session, or an audio file.
fn open_by_kind(view: &mut View, path: &std::path::Path) {
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("altaudio"))
    {
        open_session(view, path);
    } else {
        open_audio_file(view, path);
    }
}

/// Opens a session file in the Multitrack editor.
fn open_session(view: &mut View, path: &std::path::Path) {
    if let Ok(text) = std::fs::read_to_string(path) {
        view.session_source = Some((path.to_path_buf(), text));
    }
    match model::load(path) {
        Ok(s) => {
            view.scene = Scene::Multitrack;
            view.tool = shell::default_tool(Scene::Multitrack);
            view.name = s.name;
            view.selected_track = if s.tracks.is_empty() { None } else { Some(0) };
            view.tracks = s.tracks;
            view.playhead = s.playhead;
            view.end = s.end;
            view.history.clear(Some("Open"));
            view.media = s
                .media_paths
                .iter()
                .map(|p| match media::wave_data(std::path::Path::new(p)) {
                    Ok(d) => Some(std::sync::Arc::new(d)),
                    Err(e) => {
                        eprintln!("Could not read {p}: {e}");
                        None
                    }
                })
                .collect();
            for (p, w) in s.media_paths.iter().zip(view.media.clone()) {
                if let Some(w) = w {
                    load_sound(view, &w, std::path::Path::new(p), false);
                }
            }
        }
        Err(e) => {
            eprintln!("Could not open the session: {e}");
            view.chosen = Some(format!("Could not open {}: {e}", path.display()));
        }
    }
}

/// The file the person picks in the system's Open window: an audio file or a session.
#[cfg(feature = "sound")]
fn pick_file() -> Option<std::path::PathBuf> {
    rfd::FileDialog::new()
        .add_filter(
            "Audio files and sessions",
            &[
                "altaudio", "wav", "mp3", "flac", "m4a", "aac", "ogg", "opus", "aif", "aiff", "caf",
            ],
        )
        .pick_file()
}

#[cfg(not(feature = "sound"))]
fn pick_file() -> Option<std::path::PathBuf> {
    None
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let mut view = View::demo(if args.iter().any(|a| a == "--empty") {
        Scene::Empty
    } else {
        Scene::Waveform
    });
    view.sink = open_sound();
    view.recorder = open_input();
    // `--file <audio file>` opens it in the Waveform editor, read by the app's own decoder.
    if let Some(path) = args
        .iter()
        .position(|a| a == "--file")
        .and_then(|i| args.get(i + 1))
    {
        open_audio_file(&mut view, std::path::Path::new(path));
    }
    // `--session <file.altaudio>` opens a session file in the Multitrack view; each clip shows the
    // waveform of its own file when the file can be read, and the made up one when it cannot.
    if let Some(path) = args
        .iter()
        .position(|a| a == "--session")
        .and_then(|i| args.get(i + 1))
    {
        open_session(&mut view, std::path::Path::new(path));
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Altered Audio Editor (native interface preview)")
            .with_inner_size([1600.0, 900.0])
            .with_min_inner_size([1000.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Altered Audio Editor (native)",
        options,
        Box::new(move |cc| {
            theme::install_fonts(&cc.egui_ctx);
            Ok(Box::new(App { view }))
        }),
    )
}
