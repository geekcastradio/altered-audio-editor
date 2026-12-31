// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The native interface in a window: the same drawing as the pictures, live. Built into the
//! program with the app's `native-ui` feature and opened by the Experimental switch.
//! `--file <audio file>` opens a file in the Waveform editor and `--session <file.altaudio>` opens a
//! session file in the Multitrack view, both read with the app's own decoder.
//!
//! Keys: `W` shows the Waveform editor, `M` the Multitrack editor, `X` the Mixer, `E` the empty workspace.

use crate::{keys, media, model, shell, shell::Scene, shell::View, sound, theme};

/// The system's sound output, when this build has sound and the machine has an output.
#[cfg(feature = "sound")]
fn open_sound() -> Option<Box<dyn sound::Sink>> {
    // The same choice the web view saved.
    let chosen = crate::ui_switch::settings_dir().and_then(|d| {
        let all = crate::session::preferences::load_preferences(&d);
        Some(all.get("app.settings")?["output"].as_str()?.to_string())
    });
    match crate::device::Output::open(chosen.as_deref()) {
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
    Some(Box::<crate::recorder::AppRecorder>::default())
}

#[cfg(not(feature = "sound"))]
fn open_input() -> Option<Box<dyn sound::Recorder>> {
    None
}

#[cfg(not(feature = "sound"))]
fn open_sound() -> Option<Box<dyn sound::Sink>> {
    None
}

/// The preference the panels' arrangement is kept under. The web interface keeps its own.
const DOCKS: &str = "native.docks";

/// The app's own preview player, started off the window's thread because opening a file and the
/// device can take a moment.
#[derive(Default)]
struct Preview {
    #[cfg(feature = "sound")]
    player: std::sync::Arc<crate::engine::preview::PreviewPlayer>,
    #[cfg(feature = "sound")]
    pads: std::sync::Arc<crate::engine::pads::PadPlayers>,
    starting: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
}

#[cfg(feature = "sound")]
impl Preview {
    fn start(&mut self, path: std::path::PathBuf, from: f64, ctx: &egui::Context) {
        let (tx, rx) = std::sync::mpsc::channel();
        let (player, ctx) = (self.player.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(player.play(&path, from, None));
            ctx.request_repaint();
        });
        self.starting = Some(rx);
    }

    fn stop(&self) {
        self.player.stop();
    }

    /// A Soundboard pad, over whatever is playing or recording.
    fn pad(&self, i: usize, path: std::path::PathBuf) {
        let pads = self.pads.clone();
        std::thread::spawn(move || {
            let _ = pads.play(i, &path);
        });
    }

    fn stop_pads(&self) {
        let pads = self.pads.clone();
        std::thread::spawn(move || pads.stop());
    }

    /// Plays one note through an instrument. What goes wrong is not said: the note is just silent.
    fn note(&self, slot: &crate::multitrack::Slot, pitch: u8, hard: f32, long: f64) {
        let Ok(slot) = crate::chain::effect_slot(slot) else {
            return;
        };
        let player = self.player.clone();
        std::thread::spawn(move || {
            if let Ok(make) = crate::plugins::instance::audition(&slot, pitch, hard, long) {
                let _ = player.play_made(make);
            }
        });
    }

    /// Seconds into the file, while it plays.
    fn position(&self) -> Option<f64> {
        let now = self.player.status();
        now.playing.then_some(now.position)
    }
}

#[cfg(not(feature = "sound"))]
impl Preview {
    fn pad(&self, _: usize, _: std::path::PathBuf) {}
    fn stop_pads(&self) {}
    fn note(&self, _: &crate::multitrack::Slot, _: u8, _: f32, _: f64) {}
    fn start(&mut self, _: std::path::PathBuf, _: f64, _: &egui::Context) {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Err("this build has no sound".to_string()));
        self.starting = Some(rx);
    }

    fn stop(&self) {}

    fn position(&self) -> Option<f64> {
        None
    }
}

/// A folder the Drive Manager asked for, with the places when they were not known yet.
type Listing = (
    std::path::PathBuf,
    Result<Vec<crate::drive_panel::Item>, String>,
    Vec<crate::drive_panel::Place>,
);

/// Where an opened audio file goes.
#[derive(Clone, Copy)]
enum Place {
    /// Opened in the Waveform editor.
    Window,
    /// Listed in the Files panel, then put where it was let go over the tracks: which landing,
    /// and which file of it.
    Drop(u32, usize),
    /// A clip at the playhead on the selected track, or on a new track.
    Insert { as_track: bool },
    /// The sound of the session's video: a clip where the video starts.
    VideoSound,
    /// Listed in the Files panel, with whatever is open staying open.
    List,
}

/// Work done off the window's thread: reading a file's peaks and decoding its sound.
enum Job {
    /// An audio file to open in the Waveform editor, or to drop on the track at the pointer.
    Audio(std::path::PathBuf, Place),
    /// A session file to open in the Multitrack editor, of this program or another.
    Session(std::path::PathBuf),
    /// The file that takes the place of the one at the first path.
    Link(std::path::PathBuf, std::path::PathBuf),
    /// Finished takes to read back.
    Takes(Vec<sound::TakeDone>),
    /// A folder to look through for the files a session misses.
    Search(std::path::PathBuf, Vec<std::path::PathBuf>),
    /// Files of a session to look into for more audio streams.
    Others(Vec<std::path::PathBuf>),
}

/// A decoded audio file: its peaks and, with a sound output, its sound at the output's rate.
type Decoded = (crate::waveform::WaveData, Option<crate::audio::Audio>);

/// Audio streams of a file: each with its id, its name and its size.
type Others = Vec<(u32, String, (u32, u16, u64))>;

enum Done {
    Takes(Vec<crate::taking::Landed>, u32),
    Audio {
        path: std::path::PathBuf,
        /// The file that was picked, where `path` is a WAV of its sound.
        from: std::path::PathBuf,
        file: Result<Decoded, String>,
        /// The file's other audio streams.
        others: Others,
        rate: u32,
        drop: Place,
        /// Why it was not copied into the session's folder, when it should have been.
        stayed: Option<String>,
    },
    Session {
        path: std::path::PathBuf,
        text: Option<String>,
        loaded: Box<Result<model::Loaded, String>>,
        /// Of another program: that file, and what came across.
        other: Option<(std::path::PathBuf, String)>,
    },
    Link(
        std::path::PathBuf,
        std::path::PathBuf,
        Result<Decoded, String>,
    ),
    /// What such a search found: each missing file with where it is.
    Found(Vec<(std::path::PathBuf, std::path::PathBuf)>),
    /// The other audio streams of files that have some.
    Others(Vec<(std::path::PathBuf, Others)>),
}

fn decode_file(path: &std::path::Path, rate: Option<u32>) -> Result<Decoded, String> {
    decode_shown(path, rate, |_| {})
}

/// Like `decode_file`, with the share that is done told to `told`. The waveform and the sound are read side
/// by side: in a video each is a way through the whole file.
fn decode_shown(
    path: &std::path::Path,
    rate: Option<u32>,
    told: impl Fn(f64),
) -> Result<Decoded, String> {
    crate::media::wave_and_sound(path, None, rate, told)
}

/// Finished takes with their peaks and sound. One that cannot be read back stays on disk.
fn read_takes(takes: Vec<sound::TakeDone>, rate: Option<u32>) -> Vec<crate::taking::Landed> {
    takes
        .into_iter()
        .filter_map(|t| match decode_file(&t.path, rate) {
            Ok((wave, pcm)) => Some((t, wave, pcm)),
            Err(e) => {
                eprintln!("Could not read the take {}: {e}", t.path.display());
                None
            }
        })
        .collect()
}

struct App {
    /// The pointer's shape in the last frame.
    pointer_held: Option<(egui::CursorIcon, Option<crate::pointers::Own>)>,
    /// Files opened from outside come here, as this is the window that is open.
    only: Option<crate::startup::Only>,
    /// Files opened from Finder on a Mac, at the start or later.
    opened: std::sync::mpsc::Receiver<Vec<std::path::PathBuf>>,
    /// What the title bar says.
    title: String,
    /// Files that wait for the answer whether they are copied into the session's folder.
    placing: Vec<(std::path::PathBuf, Place)>,
    /// The question was asked. Closed without an answer, the files stay where they are.
    placing_asked: bool,
    /// Files let go over the window, until the pointer says where.
    dropped: Option<(Vec<std::path::PathBuf>, std::time::Instant)>,
    /// Where the pointer was with them, when the system told.
    dropped_at: Option<egui::Pos2>,
    /// Files being read for the Files panel. They join the session together.
    importing: usize,
    view: View,
    /// Files being read. Finished takes (true) are never cancelled.
    jobs: Vec<(bool, std::sync::mpsc::Receiver<Done>)>,
    /// A video being opened on another thread (the system's decoder takes a moment to start).
    /// When the graphics card began to show a video.
    card_since: Option<std::time::Instant>,
    video_job: Option<std::sync::mpsc::Receiver<Result<crate::video::Player, String>>>,
    /// The video file the open player belongs to.
    video_for: Option<std::path::PathBuf>,
    /// The Drive Manager's folder being listed, and its preview being decoded.
    listing: Option<std::sync::mpsc::Receiver<Listing>>,
    preview: Preview,
    /// What the file picked there is, being read.
    probing: Option<std::sync::mpsc::Receiver<crate::drive_panel::About>>,
    /// The video being opened becomes the session's once its pictures open.
    video_attach: bool,
    /// The decoders the open video was asked of.
    video_decoders: (bool, bool, bool),
    /// The open pictures are the session's video, so removing it closes them.
    video_from_session: bool,
    /// A Mixdown Into Video being written on another thread.
    video_mix: Option<std::sync::mpsc::Receiver<String>>,
    /// The hardware controllers, once any is asked for.
    #[cfg(feature = "sound")]
    wire: Option<crate::surface_wire::Wire>,
    /// The crash-recovery copy of unsaved changes, and when it was last looked at.
    /// The questions are answered and the window may close.
    leaving_now: bool,
    autosaved_at: std::time::Instant,
}

impl App {
    /// The main button was let go.
    fn let_go(&mut self, ctx: &egui::Context) {
        let size = ctx.content_rect().size();
        self.view.released();
        let at = ctx.input(|i| i.pointer.latest_pos());
        let rows = at.and_then(|at| self.view.drive_dropped(size.x, size.y, at));
        let rows =
            rows.filter(|r| !at.is_some_and(|a| self.view.cover_dropped(size.x, size.y, a, r)));
        if let Some((rows, at)) = rows.zip(at) {
            let l = crate::shell::layout(size.x, size.y);
            let on_editor = l.editor.contains(at);
            let on_tracks = on_editor && self.view.on_tracks();
            let rows = match on_tracks {
                true => {
                    self.drop_on_tracks(rows, at, ctx);
                    Vec::new()
                }
                false => rows,
            };
            for path in rows {
                if on_editor && path.is_file() {
                    self.open_by_kind(&path, Place::Window, ctx);
                } else if on_editor || l.files.contains(at) {
                    self.view.drive.import.push(path);
                }
            }
        }
    }

    /// Starts reading a file on another thread; the result is taken up in `finish_jobs`.
    fn spawn(&mut self, job: Job, ctx: &egui::Context) {
        use crate::session_media::Copy;
        // Settings > Session Media: a file from outside is copied into the session's folder first.
        let rule = self.view.media_rules.copy;
        if let (Job::Audio(p, place), true) = (&job, rule != Copy::Never) {
            if !self.view.media_outside(std::slice::from_ref(p)).is_empty() {
                if rule == Copy::Ask {
                    self.placing.push((p.clone(), *place));
                    ctx.request_repaint();
                    return;
                }
                return self.start(job, self.view.media_into(), ctx);
            }
        }
        self.start(job, None, ctx);
    }

    /// Asks about the files that wait, and starts them once that is answered.
    fn place_waiting(&mut self, ctx: &egui::Context) {
        if self.placing.is_empty() || self.view.modal.is_some() {
            return;
        }
        if self.view.dialog.is_some() {
            return;
        }
        if !std::mem::replace(&mut self.placing_asked, true) {
            return self.view.ask_media_copy(self.placing.len());
        }
        self.placing_asked = false;
        let copy = self.view.copy_said.take() == Some(true);
        let into = self.view.media_into().filter(|_| copy);
        for (path, place) in std::mem::take(&mut self.placing) {
            self.start(Job::Audio(path, place), into.clone(), ctx);
        }
    }

    fn start(&mut self, job: Job, into: Option<crate::session_media::Into>, ctx: &egui::Context) {
        let rate = self.view.sink.as_ref().map(|s| s.rate());
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        let take = matches!(job, Job::Takes(_));
        if matches!(job, Job::Audio(_, Place::List | Place::Drop(..))) {
            self.importing += 1;
        }
        let name = match &job {
            Job::Audio(p, _) | Job::Session(p) | Job::Link(_, p) => p
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
            Job::Takes(_) | Job::Others(..) | Job::Search(..) => String::new(),
        };
        if !name.is_empty() {
            self.view.chosen = Some(format!("Opening {name}..."));
        }
        let cache = crate::taking::cache_root(self.view.settings_dir.as_deref());
        let cache = cache.map(|c| c.join("streams"));
        std::thread::spawn(move || {
            let done = match job {
                Job::Takes(takes) => Done::Takes(read_takes(takes, rate), rate.unwrap_or(48_000)),
                Job::Audio(from, drop) => {
                    // What only the system can decode becomes a WAV in the cache first.
                    let path = match crate::system_decode::needs_system(&from) {
                        true => match &cache {
                            Some(c) => crate::system_decode::convert(&from, c),
                            None => Err("There is no cache folder for its sound.".into()),
                        },
                        false => Ok(from.clone()),
                    };
                    let path = match path {
                        Ok(p) => p,
                        Err(e) => {
                            let _ = tx.send(Done::Audio {
                                path: from.clone(),
                                from,
                                file: Err(e),
                                others: Vec::new(),
                                rate: 48_000,
                                drop,
                                stayed: None,
                            });
                            ctx.request_repaint();
                            return;
                        }
                    };
                    let (path, failed) = match &into {
                        Some(into) => into.take(&path),
                        None => (path, None),
                    };
                    let shown = crate::session_reading::Shown::new(&name);
                    let wake = ctx.clone();
                    let last = std::cell::Cell::new(0.0);
                    let told = |v: f64| {
                        if v - last.get() >= 0.01 {
                            last.set(v);
                            shown.share(v as f32);
                            wake.request_repaint();
                        }
                    };
                    // What goes to the list or a track is there at once, and is read behind it.
                    let about = match drop {
                        Place::Window => None,
                        _ => Some(crate::codecs::probe(&path)),
                    };
                    let file = match about {
                        Some(Err(e @ crate::codecs::ProbeError::NoAudio)) => Err(e.to_string()),
                        Some(Ok(i)) if i.length > 0 => {
                            let size = (i.sample_rate, i.channels, i.length);
                            Ok((crate::session_reading::stand_in(&path, size), None))
                        }
                        _ => decode_shown(&path, rate, told),
                    };
                    Done::Audio {
                        from,
                        file,
                        others: media::other_streams(&path),
                        path,
                        rate: rate.unwrap_or(48_000),
                        drop,
                        stayed: failed,
                    }
                }
                Job::Search(dir, wanted) => Done::Found(crate::missing_box::search(&dir, &wanted)),
                Job::Others(paths) => {
                    let all = paths.into_iter().map(|p| {
                        let others = media::other_streams(&p);
                        (p, others)
                    });
                    Done::Others(all.filter(|a| !a.1.is_empty()).collect())
                }
                Job::Link(old, new) => {
                    let file = decode_file(&new, rate);
                    Done::Link(old, new, file)
                }
                Job::Session(path) => {
                    // What another program made becomes a new session first.
                    let (path, other) = match crate::open_others::is_project(&path) {
                        false => (path, None),
                        true => match crate::open_others::import_to_file(&path) {
                            Ok((made, said)) => (made, Some((path, said))),
                            Err(e) => {
                                let _ = tx.send(Done::Session {
                                    path,
                                    text: None,
                                    loaded: Box::new(Err(e)),
                                    other: None,
                                });
                                ctx.request_repaint();
                                return;
                            }
                        },
                    };
                    let text = std::fs::read_to_string(&path).ok();
                    let loaded = model::load(&path);
                    Done::Session {
                        path,
                        text,
                        loaded: Box::new(loaded),
                        other,
                    }
                }
            };
            let _ = tx.send(done);
            ctx.request_repaint();
        });
        self.jobs.push((take, rx));
    }

    /// The Libraries panel asked for something the system's windows are needed for.
    fn library_want(&mut self, want: crate::libs::Want, ctx: &egui::Context) {
        use crate::libs::Want;
        match want {
            Want::Open => {
                if let Some(dir) = pick_folder() {
                    self.view.open_library(&dir);
                }
            }
            Want::Find => {
                if let Some(dir) = pick_folder() {
                    self.view.find_libraries(&dir);
                }
            }
            Want::Locate(was) => {
                if let Some(dir) = pick_folder() {
                    self.view.locate_library(&was, &dir);
                }
            }
            Want::AddFiles => {
                if let Some(files) = pick_many() {
                    self.view.add_to_library(&files, None);
                }
            }
            Want::AddPictures => {
                if let Some(files) = pick_pictures() {
                    self.view.add_to_library(&files, None);
                }
            }
            Want::Art => {
                if let Some(file) = pick_library_art() {
                    self.view.set_library_art(&[file]);
                }
            }
            Want::ExportNetwork => {
                if let Some(dir) = pick_folder() {
                    self.view.export_network(&dir);
                }
            }
            Want::ExportList => {
                let known = &self.view.libs.known;
                let n = known.len();
                if let Some(done) = save_library_list(&crate::libs::pack_list(known)) {
                    self.view.chosen = Some(match done {
                        Ok(()) => format!("Exported a list of {n} libraries. Copy the library folders to the other computer too."),
                        Err(e) => e,
                    });
                }
            }
            Want::ImportList => match pick_library_list().map(std::fs::read_to_string) {
                Some(Ok(text)) => self.view.import_library_list(&text),
                Some(Err(e)) => self.view.chosen = Some(format!("Could not read that file: {e}")),
                None => {}
            },
            Want::Drop(files, at) => {
                if self.view.on_tracks() {
                    return self.drop_on_tracks(files, at, ctx);
                }
                for path in files {
                    self.open_by_kind(&path, Place::Window, ctx);
                }
            }
        }
    }

    /// Files let go over the tracks at `at`: sessions open, audio is listed and then put there as
    /// one step, and a video becomes the session's video too.
    fn drop_on_tracks(
        &mut self,
        paths: Vec<std::path::PathBuf>,
        at: egui::Pos2,
        ctx: &egui::Context,
    ) {
        let has =
            |p: &std::path::Path, x: &str| p.extension().is_some_and(|e| e.eq_ignore_ascii_case(x));
        let mut audio = Vec::new();
        for path in crate::codecs::expand_paths(&paths) {
            if has(&path, "altaudio") || crate::open_others::is_project(&path) {
                self.open_by_kind(&path, Place::Window, ctx);
            } else if has(&path, "zip") {
                match crate::codecs::extract_audio(&path) {
                    Ok(all) => audio.extend(all),
                    Err(e) => self.view.went_wrong(&e),
                }
            } else {
                audio.push(path);
            }
        }
        if audio.is_empty() {
            return;
        }
        let (w, h) = self.view.size;
        let id = self.view.land_later(w, h, at, audio.len());
        for (n, path) in audio.into_iter().enumerate() {
            let listed = |f: &crate::shell::FileRow| {
                f.error.is_none() && f.path.as_deref() == Some(path.as_path())
            };
            if self.view.files.iter().any(listed) {
                self.view.landed(id, n, Some(path));
                continue;
            }
            self.open_by_kind(&path, Place::Drop(id, n), ctx);
        }
    }

    /// Opens what a file is: a session, or an audio file.
    fn open_by_kind(&mut self, path: &std::path::Path, drop: Place, ctx: &egui::Context) {
        // The audio inside a zip goes in a folder beside it.
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
        {
            match crate::codecs::extract_audio(path) {
                Ok(all) => all.iter().for_each(|p| self.open_by_kind(p, drop, ctx)),
                Err(e) => self.view.went_wrong(&e),
            }
            return;
        }
        let own = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("altaudio"));
        if own || crate::open_others::is_project(path) {
            // Goes the one way every session is opened, so unsaved changes are asked about.
            self.view.want_session = Some((path.to_path_buf(), false));
            ctx.request_repaint();
            return;
        }
        let job = Job::Audio(path.to_path_buf(), drop);
        let video = crate::video::looks_like_video(path);
        // With a session in front a video becomes the session's video, and its sound goes on a
        // track: the first with nothing on it, else a new one.
        let attach = video && self.view.scene == Scene::Multitrack;
        match job {
            Job::Audio(p, Place::Window) if attach => {
                self.spawn(Job::Audio(p, Place::VideoSound), ctx);
            }
            job => self.spawn(job, ctx),
        }
        // A file that may have pictures also gets its video opened, beside its sound.
        if video {
            self.open_pictures(path, ctx);
            self.video_attach = attach;
        }
    }

    /// Does what the Drive Manager asked for: lists folders, previews and imports files.
    fn run_drive(&mut self, size: egui::Vec2, ctx: &egui::Context) {
        use crate::drive_panel as panel;
        let shown = self.view.dock.rect(size.x, size.y, panel::ID) != crate::dock::HIDDEN;
        // The first time it is shown: where it was left, or Music.
        if shown && self.view.drive.folder.as_os_str().is_empty() && self.listing.is_none() {
            let saved = self
                .view
                .settings_dir
                .as_ref()
                .map(|d| crate::session::preferences::load_preferences(d));
            let saved = |k: &str| saved.as_ref().and_then(|m| m.get(k));
            let d = &mut self.view.drive;
            let yes = |k: &str| saved(k).and_then(|v| v.as_bool());
            d.audio_only = yes(panel::AUDIO_ONLY_KEY).unwrap_or(true);
            d.autoplay = yes(panel::AUTOPLAY_KEY).unwrap_or(false);
            if d.want.is_none() {
                let folder = saved(panel::FOLDER_KEY).and_then(|v| v.as_str());
                d.want = Some(folder.unwrap_or_default().into());
            }
        }
        if let Some(folder) = self
            .view
            .drive
            .want
            .clone()
            .filter(|_| self.listing.is_none())
        {
            let audio_only = self.view.drive.audio_only;
            let need_places = self.view.drive.places.is_empty();
            let (tx, rx) = std::sync::mpsc::channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let places = if need_places {
                    panel::places()
                } else {
                    Vec::new()
                };
                let mut folder = folder;
                if folder.as_os_str().is_empty() {
                    folder = places
                        .iter()
                        .find(|p| p.label == "Music")
                        .or(places.first())
                        .map(|p| p.path.clone())
                        .unwrap_or_default();
                }
                let found = panel::list(&folder, audio_only);
                let _ = tx.send((folder, found, places));
                ctx.request_repaint();
            });
            self.listing = Some(rx);
        }
        if let Some((folder, found, places)) = self.listing.as_ref().and_then(|r| r.try_recv().ok())
        {
            self.listing = None;
            let d = &mut self.view.drive;
            if !places.is_empty() {
                d.places = places;
            }
            // Another folder may have been asked for while this one was read.
            if d.want
                .as_ref()
                .is_none_or(|w| *w == folder || w.as_os_str().is_empty())
            {
                d.want = None;
            }
            d.listed(folder, found);
        }
        if std::mem::take(&mut self.view.drive.changed) {
            if let Some(dir) = self.view.settings_dir.clone() {
                let mut all = crate::session::preferences::load_preferences(&dir);
                let d = &self.view.drive;
                for (key, value) in [
                    (
                        panel::FOLDER_KEY,
                        serde_json::json!(d.folder.to_string_lossy()),
                    ),
                    (panel::AUDIO_ONLY_KEY, d.audio_only.into()),
                    (panel::AUTOPLAY_KEY, d.autoplay.into()),
                ] {
                    all.insert(key.to_string(), value);
                }
                if let Err(e) = crate::session::preferences::save_preferences(&dir, all) {
                    self.view.chosen = Some(format!("The settings were not saved: {e}"));
                }
            }
        }
        for path in std::mem::take(&mut self.view.drive.import) {
            let files = match path.is_dir() {
                true => crate::media::audio_files_in(&path),
                false => vec![path],
            };
            for file in files {
                self.open_by_kind(&file, Place::List, ctx);
            }
        }
        // What the one picked file is, read once for each.
        if let Some(got) = self.probing.as_ref().and_then(|r| r.try_recv().ok()) {
            self.probing = None;
            self.view.drive.about = Some(got);
        }
        let d = &self.view.drive;
        let single = d.single().filter(|i| i.audio).map(|i| i.path.clone());
        let known = d.about.as_ref().map(|a| &a.path);
        if let Some(path) = single.filter(|p| self.probing.is_none() && known != Some(p)) {
            let (tx, rx) = std::sync::mpsc::channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(panel::about(&path));
                ctx.request_repaint();
            });
            self.probing = Some(rx);
        }
        self.run_preview(ctx);
    }

    /// Starts, follows and ends the Drive Manager's preview. One is started at a time, so stepping
    /// quickly through a folder ends on the last file picked.
    fn run_preview(&mut self, ctx: &egui::Context) {
        let busy = self.view.playing || self.view.recording;
        if let Some(rx) = &self.preview.starting {
            let Ok(got) = rx.try_recv() else { return };
            self.preview.starting = None;
            if let Err(e) = got {
                self.view.drive.playing = None;
                self.view.chosen = Some(format!("Could not preview: {e}"));
            }
        }
        match self.view.drive.want_preview.take() {
            Some(Some((path, from))) if !self.view.recording => {
                // One thing plays at a time.
                if self.view.playing {
                    self.view.press(crate::shell::Transport::Stop);
                }
                self.view.drive.playing = Some(path.clone());
                self.view.drive.position = from;
                self.preview.start(path, from, ctx);
                return;
            }
            Some(_) => {
                self.view.drive.playing = None;
                self.preview.stop();
            }
            // The transport takes the output over.
            None if busy && self.view.drive.playing.take().is_some() => self.preview.stop(),
            None => {}
        }
        if self.view.drive.playing.is_some() {
            match self.preview.position() {
                Some(at) => self.view.drive.position = at,
                None => self.view.drive.playing = None,
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    fn open_pictures(&mut self, path: &std::path::Path, ctx: &egui::Context) {
        let (tx, rx) = std::sync::mpsc::channel();
        self.video_for = Some(path.to_path_buf());
        self.video_decoders = crate::videoops::decoders();
        self.video_attach = false;
        if crate::videoops::on_card() {
            self.view.card_in_use(Some(false));
            self.card_since = Some(std::time::Instant::now());
        }
        let path = path.to_path_buf();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let player = match crate::videoops::on_card() {
                true => crate::video::Player::open_for_card(&path, crate::video_gpu::takes),
                false => crate::video::Player::open(&path),
            };
            let _ = tx.send(player);
            ctx.request_repaint();
        });
        self.video_job = Some(rx);
    }

    /// Keeps the open pictures the session's: after a session opens, an undo, or Remove.
    fn follow_session_video(&mut self, ctx: &egui::Context) {
        // Pictures for a while and still here: the card is good.
        let long = std::time::Duration::from_secs(15);
        if self.card_since.is_some_and(|s| s.elapsed() > long) && self.video_job.is_none() {
            self.card_since = None;
            self.view.card_in_use(Some(true));
        }
        if self.view.scene != Scene::Multitrack {
            // A video open by itself, beside its sound: another decoder chosen opens it again.
            let other = self.video_decoders != crate::videoops::decoders();
            if other && !self.video_from_session && !self.video_attach {
                self.video_decoders = crate::videoops::decoders();
                if let Some(path) = self.video_for.clone() {
                    self.open_pictures(&path, ctx);
                }
            }
            return;
        }
        let want = self.view.master.video.as_ref().map(|v| v.path.clone());
        // Another decoder chosen opens the video again.
        if self.video_decoders != crate::videoops::decoders() {
            self.video_decoders = crate::videoops::decoders();
            let open = self.video_for.take();
            // One that is open by itself is no session's to open again.
            if let (Some(path), None, false) = (open, &want, self.video_from_session) {
                self.open_pictures(&path, ctx);
            }
        }
        match want {
            Some(path) if self.video_for.as_ref() != Some(&path) => {
                self.open_pictures(&path, ctx);
                self.video_from_session = true;
            }
            // Removed from the session: close what was open for it.
            None if self.video_from_session => {
                self.video_from_session = false;
                self.video_for = None;
                self.video_job = None;
                self.view.close_video();
            }
            _ => {}
        }
    }

    /// The pointer's shape. While a button is held it stays what it was at the press, however far
    /// the hand strays from the edge or the knob that was taken.
    fn show_pointer(
        &mut self,
        ctx: &egui::Context,
        size: egui::Vec2,
        at: Option<egui::Pos2>,
        frame: &eframe::Frame,
    ) {
        use egui::CursorIcon as C;
        let now = at.map(|at| {
            let shape = self.view.pointer_shape(size.x, size.y, at);
            let own = shape.and_then(|_| self.view.own_pointer(size.x, size.y, at));
            (shape.unwrap_or(C::Default), own)
        });
        let Some(now) = now else {
            self.pointer_held = None;
            return;
        };
        let down = ctx.input(|i| i.pointer.primary_down());
        let (shape, own) = match (down, self.pointer_held) {
            (true, Some(_)) if matches!(now.0, C::Grabbing | C::Copy) => now,
            (true, Some(held)) => held,
            _ => now,
        };
        self.pointer_held = Some((shape, own));
        ctx.set_cursor_icon(shape);
        crate::own_loop::point(frame.winit_window().map(|w| &**w), own, shape, ctx);
    }

    /// Takes up the files the worker threads have finished with.
    fn finish_jobs(&mut self, ctx: &egui::Context) {
        let mut finished = Vec::new();
        self.jobs.retain(|(_, rx)| match rx.try_recv() {
            Ok(done) => {
                finished.push(done);
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(_) => false,
        });
        let view = &mut self.view;
        let mut beside: Vec<(std::path::PathBuf, std::path::PathBuf)> = Vec::new();
        let mut sessions = Vec::new();
        let mut new = Vec::new();
        for done in finished {
            if let Done::Audio {
                stayed: Some(why), ..
            } = &done
            {
                view.say_center(format!("1 file could not be copied into the session folder. The session uses it where it is. {why}"), None);
            }
            if let Done::Audio {
                drop: Place::List | Place::Drop(..),
                ..
            } = &done
            {
                self.importing = self.importing.saturating_sub(1);
            }
            match done {
                Done::Takes(takes, rate) => {
                    view.land_takes(takes, rate);
                    if let Some(after) = view.after_take.take() {
                        view.leave_next(after);
                    }
                }
                Done::Audio {
                    path,
                    from,
                    file,
                    others,
                    rate,
                    drop,
                    ..
                } => match file {
                    Err(e)
                        if matches!(drop, Place::VideoSound)
                            && e.contains(&crate::codecs::ProbeError::NoAudio.to_string()) =>
                    {
                        view.chosen =
                            Some("This video has no sound. The picture was added.".into());
                    }
                    Err(e) => {
                        view.say_wrong(format!("Could not open {}: {e}", path.display()));
                        view.list_unread(&path, Some(e), false);
                        if let Place::Drop(id, n) = drop {
                            view.landed(id, n, None);
                        }
                    }
                    Ok((wave, pcm)) => {
                        view.last_dir = from.parent().map(std::path::Path::to_path_buf);
                        if !matches!(drop, Place::Insert { .. }) {
                            view.note_recent(&from);
                        }
                        let name = wave.name.clone();
                        if !matches!(drop, Place::Window) && wave.is_stand_in() {
                            new.push(path.clone());
                        }
                        match drop {
                            Place::Drop(id, n) => {
                                view.list_read(Some(&path), wave, pcm, rate);
                                view.landed(id, n, Some(path.clone()));
                            }
                            Place::Insert { as_track } => {
                                view.list_read(Some(&path), wave, pcm, rate);
                                view.join_imported();
                                view.insert_listed(as_track, &path, None);
                            }
                            Place::VideoSound => {
                                view.list_read(Some(&path), wave, pcm, rate);
                                view.join_imported();
                                view.insert_video_sound(&path);
                            }
                            Place::List => {
                                view.list_read(Some(&path), wave, pcm, rate);
                            }
                            Place::Window => {
                                view.add_file(wave);
                                if let Some(f) =
                                    view.selected_file.and_then(|i| view.files.get_mut(i))
                                {
                                    f.path = Some(path.clone());
                                }
                                if let Some(pcm) = pcm {
                                    let open = view.wave.clone();
                                    view.open_audio(&open, pcm, rate);
                                }
                                view.load_cues(&path);
                            }
                        }
                        view.chosen = Some(format!("Opened {name}"));
                        view.list_streams(&path, &others);
                    }
                },
                Done::Others(all) => {
                    for (path, others) in all {
                        view.list_streams(&path, &others);
                    }
                }
                Done::Found(found) => {
                    view.missing_found(found.len());
                    beside.extend(found);
                }
                Done::Link(old, new, file) => match file {
                    Ok((wave, pcm)) => {
                        view.link_file(&old, &new, wave, pcm);
                        let linked = !view.still_missing(&old);
                        view.missing_linked(&old, &new, Some(linked));
                    }
                    Err(e) => {
                        view.missing_linked(&old, &new, Some(false));
                        view.chosen = Some(format!("Could not read {}: {e}", new.display()));
                    }
                },
                Done::Session {
                    path,
                    text,
                    loaded,
                    other,
                } => match *loaded {
                    Err(e) => view.say_wrong(format!("Could not open {}: {e}", path.display())),
                    Ok(s) => {
                        let from = other.as_ref().map_or(&path, |o| &o.0).clone();
                        view.last_dir = from.parent().map(std::path::Path::to_path_buf);
                        if other.is_some() {
                            view.made_at = Some(path.clone());
                        }
                        // A recovered copy is not a file to come back to.
                        if other.is_some() || view.made_at.as_ref() != Some(&path) {
                            view.note_recent(&from);
                        }
                        view.set_aside();
                        view.session_source = text.map(|t| (path.clone(), t));
                        view.front_editor();
                        view.change_sides(Scene::Multitrack);
                        view.scene = Scene::Multitrack;
                        view.follow_history();
                        view.tool = shell::default_tool(Scene::Multitrack);
                        // A session goes by its file's name, unless it has none of its own yet.
                        let new = view.made_at.as_ref() == Some(&path);
                        view.name = match from.file_stem().filter(|_| !new || other.is_some()) {
                            Some(stem) => stem.to_string_lossy().into_owned(),
                            None => s.name,
                        };
                        view.session_rate = s.rate;
                        view.selected_track = None;
                        view.tracks = s.tracks;
                        view.master = s.master;
                        view.picked_markers.clear();
                        view.playhead = s.playhead;
                        view.end = s.end;
                        view.mt_view = s.view;
                        view.media_src.clear();
                        view.save_to = None;
                        let new = view.made_at.take().is_some_and(|p| p == path);
                        view.unsaved_new = new;
                        view.history.clear(Some(match (&other, new) {
                            (Some(_), _) => "Import Session",
                            (_, true) => "New Session",
                            _ => "Open",
                        }));
                        view.media = Vec::new();
                        for ((path, size), there) in
                            s.media_paths.iter().zip(&s.media_sizes).zip(&s.media_there)
                        {
                            let path = std::path::Path::new(path);
                            let wave = (*there).then(|| {
                                std::sync::Arc::new(crate::session_reading::stand_in(path, *size))
                            });
                            if let Some(w) = &wave {
                                view.waits.push(crate::session_reading::Waits {
                                    wave: std::sync::Arc::downgrade(w),
                                    path: path.to_path_buf(),
                                    share: 0.0,
                                });
                            }
                            view.media.push(wave);
                        }
                        view.list_session_files(&s.media_paths, &s.media_streams);
                        let more = s.media_paths.iter().map(std::path::PathBuf::from);
                        sessions.extend(more.filter(|p| crate::video::looks_like_video(p)));
                        let wake = ctx.clone();
                        view.read_session_files(move || wake.request_repaint());
                        view.chosen = Some(match other {
                            Some((_, said)) => said,
                            None => format!("Opened {}", path.display()),
                        });
                        view.recovered_opened(&path);
                        view.ask_missing();
                        view.ask_late_clips();
                    }
                },
            }
        }
        beside.dedup();
        for (old, new) in beside {
            self.view.missing_linked(&old, &new, None);
            self.start(Job::Link(old, new), None, ctx);
        }
        if !new.is_empty() {
            let wake = ctx.clone();
            self.view
                .read_new_files(&new, move || wake.request_repaint());
        }
        if !sessions.is_empty() {
            self.start(Job::Others(sessions), None, ctx);
        }
        let wake = ctx.clone();
        self.view
            .read_wanted_streams(move || wake.request_repaint());
        self.view.drop_lost_streams();
        if self.importing == 0 {
            self.view.join_imported();
            self.view.finish_landings();
        }
    }
}

/// Where a button went down in this frame, not where the pointer has got to since.
fn pressed_at(ctx: &egui::Context, which: egui::PointerButton) -> Option<egui::Pos2> {
    ctx.input(|i| {
        let press = |e: &egui::Event| match e {
            egui::Event::PointerButton {
                pos,
                button,
                pressed: true,
                ..
            } if *button == which => Some(*pos),
            _ => None,
        };
        let last = i.events.iter().rev().find_map(press);
        last.or(i.pointer.interact_pos())
    })
}

/// The app's autosave folder.
fn autosave_dir(view: &View) -> Option<std::path::PathBuf> {
    view.settings_dir.as_ref().map(|d| d.join("autosave"))
}

#[cfg(feature = "sound")]
impl App {
    /// What hardware controllers sent, and what goes back to them.
    fn hear_surface(&mut self, ctx: &egui::Context) {
        use crate::surface::Say;
        use crate::surface_wire::{Heard, Wire};
        while let Some(heard) = self.wire.as_ref().and_then(|w| w.heard.try_recv().ok()) {
            match heard {
                Heard::Messages(all) => self.view.surface_heard(&all),
                Heard::Ports(names) => {
                    self.view.keyboards_found(&names);
                    self.view.surface.found = Some(names);
                }
            }
        }
        if let Some(soon) = self.view.surface_tick() {
            ctx.request_repaint_after(soon);
        }
        for say in std::mem::take(&mut self.view.surface.say) {
            // Without a device chosen there is no thread to start.
            let nothing = [Say::Open(Vec::new()), Say::Keys(Some(Vec::new()))];
            if self.wire.is_none() && nothing.contains(&say) {
                continue;
            }
            let wire = self.wire.get_or_insert_with(|| {
                let ctx = ctx.clone();
                Wire::new(move || ctx.request_repaint())
            });
            wire.say(say);
        }
    }
}

/// How soon a recovery copy that could not be written is tried again.
const AUTOSAVE_AGAIN: std::time::Duration = std::time::Duration::from_secs(15);

impl App {
    /// Asks for a name, then writes the copy of the video on another thread.
    fn start_video_mix(&mut self, ctx: &egui::Context) {
        let Some(video) = self.view.master.video.clone() else {
            return;
        };
        let Some(out) = pick_video_copy(&video.path) else {
            self.view.chosen = Some("Not saved".into());
            return;
        };
        let rate = self.view.sink.as_ref().map_or(48_000, |s| s.rate());
        let sources = self.view.mix_sources(rate);
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        self.view.chosen = Some("Writing the video...".into());
        std::thread::spawn(move || {
            let note = crate::video_mix::write(&video.path, video.offset, &sources, rate, &out)
                .unwrap_or_else(|e| format!("Could not write the video: {e}"));
            let _ = tx.send(note);
            ctx.request_repaint();
        });
        self.video_mix = Some(rx);
    }
}

/// Opens one of the Help pages in the person's own browser.
fn open_page(url: &str) -> Result<(), String> {
    let mut c = if cfg!(windows) {
        let mut c = std::process::Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open")
    } else {
        std::process::Command::new("xdg-open")
    };
    c.arg(url).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Asks where to save a session.
#[cfg(feature = "sound")]
fn pick_session_place(name: &str) -> Option<std::path::PathBuf> {
    rfd::FileDialog::new()
        .set_title("Save Session As")
        .set_file_name(format!("{name}.altaudio"))
        .add_filter("Altered Audio session", &["altaudio"])
        .save_file()
}

#[cfg(not(feature = "sound"))]
fn pick_session_place(_: &str) -> Option<std::path::PathBuf> {
    None
}

/// Asks for a MIDI file: one to read, or with a name where to write one.
#[cfg(feature = "sound")]
fn pick_midi(save_as: Option<&str>) -> Option<std::path::PathBuf> {
    let d = rfd::FileDialog::new().add_filter("MIDI file (.mid)", &["mid", "midi"]);
    let Some(name) = save_as else {
        return d.set_title("Import MIDI File").pick_file();
    };
    let path = d
        .set_title("Export MIDI File")
        .set_file_name(format!("{name}.mid"))
        .save_file()?;
    Some(if path.extension().is_none() {
        path.with_extension("mid")
    } else {
        path
    })
}

#[cfg(not(feature = "sound"))]
fn pick_midi(_: Option<&str>) -> Option<std::path::PathBuf> {
    None
}

#[cfg(feature = "sound")]
fn pick_video() -> Option<std::path::PathBuf> {
    rfd::FileDialog::new()
        .set_title("Open Video")
        .add_filter(
            "Video files",
            &["mp4", "m4v", "mov", "mkv", "wmv", "avi", "asf"],
        )
        .pick_file()
}

#[cfg(not(feature = "sound"))]
fn pick_video() -> Option<std::path::PathBuf> {
    None
}

#[cfg(feature = "sound")]
fn pick_video_copy(video: &std::path::Path) -> Option<std::path::PathBuf> {
    let stem = video
        .file_stem()
        .map_or_else(|| "video".into(), |s| s.to_string_lossy().into_owned());
    rfd::FileDialog::new()
        .set_title("Mixdown Into Video")
        .set_file_name(format!("{stem} mixed.mp4"))
        .add_filter("MP4 video", &["mp4", "m4v", "mov"])
        .save_file()
}

#[cfg(not(feature = "sound"))]
fn pick_video_copy(_: &std::path::Path) -> Option<std::path::PathBuf> {
    None
}

impl App {
    /// Copy, Cut and Paste come from the system as events with no key. In a field they are the
    /// field's; anywhere else they become the keys the commands know. None when it was the field's.
    fn clipboard_key(&mut self, ev: egui::Event, ctx: &egui::Context) -> Option<egui::Event> {
        let held = ctx.input(|i| i.modifiers);
        let (cut, key) = match &ev {
            egui::Event::Copy => (false, egui::Key::C),
            egui::Event::Cut => (true, egui::Key::X),
            egui::Event::Paste(_) | egui::Event::PasteImage(_) => (false, egui::Key::V),
            _ => return Some(ev),
        };
        if self.view.editing_text() {
            match ev {
                egui::Event::Paste(t) => self.view.type_text(&t),
                egui::Event::PasteImage(_) => {}
                _ => {
                    if let Some(t) = self.view.text_copied(cut) {
                        ctx.copy_text(t);
                    }
                }
            }
            return None;
        }
        // On Windows Shift+Delete is sent as Cut: here it is Ripple Delete.
        if cut && held.shift && !held.ctrl {
            return Some(plain_key(egui::Key::Delete, egui::Modifiers::SHIFT));
        }
        // Paste is only sent when the system's clipboard holds something, so a copy leaves a word.
        if key != egui::Key::V && self.view.dialog.is_none() {
            ctx.copy_text("Altered Audio Editor".into());
        }
        Some(plain_key(key, egui::Modifiers::CTRL))
    }
}

fn plain_key(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// Where the pointer is in the window while another program's files are dragged over it. The window
/// library does not say; Windows does.
#[cfg(windows)]
fn pointer_over(w: &winit::window::Window, per_point: f32) -> Option<egui::Pos2> {
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetCursorPos(at: *mut Point) -> i32;
    }
    let mut at = Point { x: 0, y: 0 };
    // SAFETY: the call writes one point to where it is told to.
    if unsafe { GetCursorPos(&mut at) } == 0 {
        return None;
    }
    let from = w.inner_position().ok()?;
    let (x, y) = ((at.x - from.x) as f32, (at.y - from.y) as f32);
    Some(egui::pos2(x / per_point, y / per_point))
}

#[cfg(not(windows))]
fn pointer_over<W>(_: &W, _: f32) -> Option<egui::Pos2> {
    None
}

impl eframe::App for App {
    fn on_exit(&mut self) {
        self.view.card_in_use(None);
        // A take still running is ended first, so it is in what gets kept.
        if self.view.recording {
            self.view.press(shell::Transport::Record);
        }
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while self.view.taking.is_some() && std::time::Instant::now() < until {
            if let Some(takes) = self.view.takes_done() {
                let rate = self.view.sink.as_ref().map(|s| s.rate());
                let landed = read_takes(takes, rate);
                self.view.land_takes(landed, rate.unwrap_or(48_000));
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        if self.view.discard {
            self.view.forget_copies();
        } else {
            // Closed with unsaved changes: the app offers them at its next start.
            self.view.keep_copy();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let began = std::time::Instant::now();
        self.view.plug.owner = window_handle(frame);
        // Settings > Appearance > Interface size.
        if ui.ctx().zoom_factor() != self.view.prefs.size {
            ui.ctx().set_zoom_factor(self.view.prefs.size);
        }
        // How long this frame holds the window's thread, for Help > Show Log.
        let (frame_began, frame_start) = (std::time::Instant::now(), crate::modal::now_ms());
        let ctx = ui.ctx().clone();
        let (size_now, pos_now) = (
            ctx.content_rect().size(),
            ctx.input(|i| i.pointer.hover_pos()),
        );
        self.view.shift = ctx.input(|i| i.modifiers.shift);
        self.view.alt = ctx.input(|i| i.modifiers.alt);
        self.view.ctrl = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
        // The system spreads a notch of the wheel over many frames. What moves by the pixel follows
        // that; what moves a step at a time gets one step for a notch.
        let (sideways, scroll, lines) = ctx.input(|i| {
            let turned = |e: &egui::Event| match e {
                egui::Event::MouseWheel { unit, delta, .. } => match unit {
                    egui::MouseWheelUnit::Line => delta.y,
                    egui::MouseWheelUnit::Point => delta.y / 40.0,
                    egui::MouseWheelUnit::Page => delta.y * 10.0,
                },
                _ => 0.0,
            };
            let smooth = i.smooth_scroll_delta;
            (smooth.x, smooth.y, i.events.iter().map(turned).sum::<f32>())
        });
        if let Some(at) = pos_now {
            let (w, h) = (size_now.x, size_now.y);
            self.view.wheel_sideways(w, h, at, sideways);
            let notches = self.view.notches(lines);
            if !self.view.scroll_lanes(w, h, at, scroll) {
                for _ in 0..notches.abs().min(20) {
                    self.view.wheel(w, h, at, notches.signum() as f32);
                }
            }
            // With Ctrl held the wheel is a zoom of its own, above.
            if !self.view.ctrl {
                let pinch = ctx.input(|i| i.zoom_delta());
                self.view.zoom_wheel(w, h, at, pinch);
            }
        }
        if self.view.rows_waiting() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if self.view.notice_tick() {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
        if let Some(left) = self.view.message_tick() {
            ctx.request_repaint_after(left + std::time::Duration::from_millis(20));
        }
        if self.view.modal_tick() {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
        self.view.text_settle();
        let events = ctx.input(|i| i.events.clone());
        let mut menu_had = false;
        let mut space_used = false;
        let mut chorded = false;
        for ev in events {
            // The system's clipboard keys arrive as events of their own, not as keys.
            let ev = match self.clipboard_key(ev, &ctx) {
                Some(ev) => ev,
                None => continue,
            };
            // The letter of a shortcut can come as text too. With both keys held it is a symbol of
            // the keyboard's own (AltGr), which is meant.
            match &ev {
                egui::Event::Key {
                    pressed: true,
                    modifiers: m,
                    ..
                } => chorded = (m.ctrl || m.command) != m.alt,
                egui::Event::Text(_) if std::mem::take(&mut chorded) => continue,
                _ => {}
            }
            // Keyboard Shortcuts is waiting for a command's new keys: they reach nothing else.
            if let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = &ev
            {
                let name = match key {
                    egui::Key::Escape => Some("Escape".to_string()),
                    k => keys::key_name(*k),
                };
                if let Some(key) = name {
                    let press = keys::Press {
                        ctrl: modifiers.ctrl || modifiers.command,
                        alt: modifiers.alt,
                        shift: modifiers.shift,
                        key,
                    };
                    if self.view.catch_keys(&press) {
                        continue;
                    }
                    if self.view.menu_key(&press, size_now.x, size_now.y) {
                        menu_had |= press.key == "Escape";
                        continue;
                    }
                    if self.view.reach_key(&press, size_now.x, size_now.y) {
                        // The letter Space types is not for what it just opened.
                        space_used = press.key == "Space";
                        continue;
                    }
                }
            }
            if let egui::Event::Text(t) = &ev {
                if std::mem::take(&mut space_used) && t == " " {
                    continue;
                }
                if self.view.menu_text(t) {
                    continue;
                }
                self.view.type_text(t);
            }
            if let egui::Event::Key {
                key: egui::Key::Enter,
                pressed: true,
                ..
            } = &ev
            {
                if self.view.newline() {
                    continue;
                }
            }
            if let egui::Event::Key {
                key: k @ (egui::Key::Enter | egui::Key::Escape),
                pressed: true,
                ..
            } = &ev
            {
                if self.view.small.typing.is_some() || self.view.small.list.is_some() {
                    if *k == egui::Key::Enter {
                        let of = self.view.small.typing.as_ref().map(|t| t.0);
                        self.view.small_commit();
                        if of == Some(crate::modal::ID) {
                            self.view.modal_enter();
                        }
                    } else if self.view.searching() {
                        self.view.close_modal();
                    } else {
                        // Escape leaves a dialog whole, whatever field is in use.
                        let of = self.view.small.typing.as_ref().map(|t| t.0);
                        let list = self.view.small.list.is_some();
                        self.view.small_cancel();
                        if of == Some(crate::modal::ID) && !list {
                            self.view.modal_key(false);
                        }
                    }
                    continue;
                }
                if self.view.modal.is_some() {
                    self.view.modal_key(*k == egui::Key::Enter);
                    continue;
                }
            }
            if let (
                true,
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                },
            ) = (self.view.roll_open(), &ev)
            {
                if let Some(name) = keys::key_name(*key) {
                    self.view.roll_key(&keys::Press {
                        ctrl: modifiers.ctrl || modifiers.command,
                        alt: modifiers.alt,
                        shift: modifiers.shift,
                        key: name,
                    });
                }
            }
            // While something is typed the keyboard is that field's: no letter is a shortcut.
            if let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = &ev
            {
                let press = keys::key_name(*key).map(|key| keys::Press {
                    ctrl: modifiers.ctrl || modifiers.command,
                    alt: modifiers.alt,
                    shift: modifiers.shift,
                    key,
                });
                if press.is_some_and(|p| self.view.text_key(&p)) {
                    continue;
                }
            }
            if self.view.dialog.is_some() || self.view.modal.is_some() {
                continue;
            }
            // The star has no key of its own here, only the letter it types.
            if matches!(&ev, egui::Event::Text(t) if t == "*") && self.view.caret_here().is_none() {
                let press = keys::Press {
                    key: "*".into(),
                    ..Default::default()
                };
                self.view.key_pressed(&press, size_now.x, size_now.y);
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
                    // Shortcut text puts a plain letter in capitals and Shift in front of a symbol.
                    self.view.key_pressed(&press, size_now.x, size_now.y);
                }
            }
        }
        if let Some(path) = self.view.want_recent.take() {
            self.open_by_kind(&path, Place::Window, &ctx);
        }
        self.place_waiting(&ctx);
        if let Some((path, temporary)) = self.view.take_wanted_session() {
            self.view.made_at = temporary.then(|| path.clone());
            self.spawn(Job::Session(path), &ctx);
        }
        if let Some(req) = self.view.session_save.take() {
            self.view.chosen = Some(match save_session(&req) {
                Ok(saved) => {
                    self.view.session_saved(&req.target, &saved);
                    self.view.note_recent(&req.target);
                    if let Some(dir) = autosave_dir(&self.view) {
                        self.view.autosave.clear(Some(&req.original), &dir);
                    }
                    say_saved(&req.target, &saved)
                }
                Err(e) => {
                    // Not written, so nothing closes.
                    self.view.leaving = None;
                    let said = format!("Could not save {}: {e}", req.target.display());
                    self.view.say_wrong(said.clone());
                    said
                }
            });
        }
        if self.view.session_dirty() {
            // Wake even when nobody touches the window, so the copy is still made.
            let every = self
                .view
                .autosave_minutes
                .map(|m| std::time::Duration::from_secs_f64(m.clamp(1.0, 120.0) * 60.0));
            if let Some(every) = every {
                ctx.request_repaint_after(every);
            }
            if every.is_some() {
                self.view.remember_session();
            }
            if let Some(e) = every.filter(|e| self.autosaved_at.elapsed() >= *e) {
                let now = std::time::Instant::now();
                let wait = match self.view.keep_copy() {
                    true => e,
                    false => AUTOSAVE_AGAIN,
                };
                self.autosaved_at = now.checked_sub(e - wait).unwrap_or(now);
                ctx.request_repaint_after(wait);
            }
        } else {
            self.autosaved_at = std::time::Instant::now();
        }
        if self.view.settings_dir.is_none() {
            self.view.settings_dir = crate::ui_switch::settings_dir();
            // There is a view to go back to only where the web interface is built in too.
            self.view.in_program = !crate::alone::is();
            if let Some(root) = crate::taking::cache_root(self.view.settings_dir.as_deref()) {
                crate::startup::use_cache(&root);
            }
            self.view.read_recent();
            self.view.read_workspaces();
            self.view.load_shortcuts();
            self.view.scrub_audio = self
                .view
                .settings_dir
                .as_deref()
                .is_some_and(crate::scrub::setting);
            if let Some(dir) = self.view.settings_dir.clone() {
                self.view.load_settings();
                // The output was opened by the same settings when the window started.
                self.view.devices_changed = false;
                self.view.load_choices(&dir);
                crate::plugins::load(&dir);
                let off = |key: &str| {
                    crate::session::preferences::load_preferences(&dir).get(key)
                        == Some(&serde_json::Value::Bool(false))
                };
                self.view.looks.fx_by_hand = off("audiofx.auto");
                self.view.looks.sound_by_hand = off("soundtypes.auto");
                if let Some(v) = crate::session::preferences::load_preferences(&dir)
                    .get(crate::metadata_panel::SETS_KEY)
                {
                    self.view.meta.sets = crate::metadata_rules::sanitize_sets(v);
                }
                if let Some(v) = crate::session::preferences::load_preferences(&dir)
                    .get(crate::small_panels::PADS_KEY)
                {
                    self.view.load_pads(v);
                }
                self.view.quickpass_kept();
                self.view.batch_kept();
                self.view.chain_kept();
                let columns = self.view.saved_value("markers.columns");
                self.view.load_marker_columns(&columns);
                if let Some(v) = crate::session::preferences::load_preferences(&dir).get(DOCKS) {
                    self.view.restore_docks(v);
                }
                self.view.read_web_workspaces();
                let on = |key| crate::window_commands::app_setting(&dir, key, true);
                self.view.return_on_stop = on("returnOnStop");
                self.view.stop_at_selection = on("stopAtSelectionEnd");
                if !self.view.offer_recovery() {
                    self.view.open_welcome();
                }
                // Nothing else may move for a while, and what was just opened has to be seen.
                ctx.request_repaint();
            }
            self.view.load_user_presets();
        }
        // Saved once a drag has ended, not on every step of it.
        if self.view.dock_changed && !ctx.input(|i| i.pointer.primary_down()) {
            self.view.dock_changed = false;
            if let Some(dir) = self.view.settings_dir.clone() {
                let mut all = crate::session::preferences::load_preferences(&dir);
                all.insert(DOCKS.to_string(), self.view.saved_docks());
                if let Err(e) = crate::session::preferences::save_preferences(&dir, all) {
                    self.view.chosen = Some(format!("The arrangement was not saved: {e}"));
                }
            }
        }
        self.show_pointer(&ctx, size_now, pos_now, frame);
        if let Some(url) = self.view.want_page.take() {
            if let Err(e) = open_page(url) {
                self.view.chosen = Some(format!("The page did not open: {e}"));
            }
        }
        if std::mem::take(&mut self.view.want_minimize) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        if std::mem::take(&mut self.view.want_save_as) {
            match pick_session_place(&self.view.name) {
                Some(p) => {
                    self.view.save_to = Some(p);
                    self.view.save_session();
                }
                None => {
                    self.view.leaving = None;
                    self.view.chosen = Some("Not saved".into());
                }
            }
        }
        // Closing the window asks about unsaved changes first, as Exit does.
        if ctx.input(|i| i.viewport().close_requested()) && !self.leaving_now {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if self.view.dialog.is_none() {
                self.view.leave(crate::window_commands::After::Exit);
            }
        }
        self.view.look_for_updates();
        self.view.late_tick();
        if let Some(wait) = self.view.tidy_tick() {
            ctx.request_repaint_after(wait);
        }
        let asked = self.only.iter().flat_map(|o| o.asked.try_iter());
        let asked: Vec<_> = asked.chain(self.opened.try_iter()).collect();
        for files in asked {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            for f in files {
                self.open_by_kind(&f, Place::Window, &ctx);
            }
        }
        let title = self.view.window_title();
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
        self.view.system_light = ctx.input(|i| i.raw.system_theme) == Some(egui::Theme::Light);
        if self.view.poll_updates() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        if std::mem::take(&mut self.view.want_exit) && !self.view.update_instead() {
            self.leaving_now = true;
            if let Some(w) = frame.winit_window() {
                keep_place(w);
            }
            if std::mem::take(&mut self.view.to_web) {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe).arg("--ui=web").spawn();
                }
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if std::mem::take(&mut self.view.want_stems) {
            if let Some(dir) = pick_folder() {
                self.view.export_stems(&dir);
            }
        }
        if std::mem::take(&mut self.view.want_playlist) {
            if let Some(dir) = pick_folder() {
                self.view.export_playlist(&dir);
            }
        }
        if std::mem::take(&mut self.view.want_new_folder) {
            if let Some(dir) = pick_folder() {
                self.view.new_session_folder(&dir);
            }
        }
        if std::mem::take(&mut self.view.plug.want_folder) {
            if let Some(dir) = pick_folder() {
                self.view.plugin_folder(&dir);
            }
        }
        if self.view.poll_part_work() | self.view.poll_remix() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if std::mem::take(&mut self.view.want_split_files) {
            self.view
                .split_files_picked(pick_many().unwrap_or_default());
        }
        if std::mem::take(&mut self.view.want_split_folder) {
            if let Some(dir) = pick_folder() {
                self.view.split_into(&dir);
            }
        }
        if std::mem::take(&mut self.view.want_chain) {
            if let Some(path) = pick_chain() {
                self.view.run_chain(&path);
            }
        }
        if std::mem::take(&mut self.view.want_insert_session) {
            if let Some(path) = pick_session_file() {
                self.view.insert_session(&path);
            }
        }
        if std::mem::take(&mut self.view.want_tags) {
            if let Some(path) = pick_file() {
                self.view.open_tags(&path);
            }
        }
        if std::mem::take(&mut self.view.midi.want_import) {
            if let Some(path) = pick_midi(None) {
                self.view.import_midi(&path);
            }
        }
        if std::mem::take(&mut self.view.midi.want_export) {
            let name = self.view.name.clone();
            if let Some(path) = pick_midi(Some(&name)) {
                self.view.export_midi(&path);
            }
        }
        if let Some((slot, pitch, hard, long)) = self.view.midi.want_note.take() {
            self.preview.note(&slot, pitch, hard, long);
        }
        if std::mem::take(&mut self.view.want_sesx) {
            if let Some(path) = pick_sesx(&self.view.sesx_name()) {
                self.view.export_sesx(&path);
            }
        }
        if let Some(t) = self.view.want_save_text.take() {
            let result = save_text(&t);
            match result {
                Some(Ok(p)) => self.view.finished_save_text(Ok(p)),
                Some(Err(e)) => self.view.finished_save_text(Err(e)),
                None => self.view.chosen = Some("Not saved".into()),
            }
        }
        if std::mem::take(&mut self.view.want_video_file) {
            if let Some(path) = pick_video() {
                if self.view.set_video(path.clone()) && !self.view.plays_file(&path) {
                    self.spawn(Job::Audio(path, Place::VideoSound), &ctx);
                }
            }
        }
        if std::mem::take(&mut self.view.want_video_mix) {
            self.start_video_mix(&ctx);
        }
        if let Some(rx) = &self.video_mix {
            match rx.try_recv() {
                Ok(note) => {
                    self.view.chosen = Some(note);
                    self.video_mix = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(_) => self.video_mix = None,
            }
        }
        self.follow_session_video(&ctx);
        if let Some(rx) = &self.video_job {
            match rx.try_recv() {
                Ok(Ok(player)) => {
                    player.set_repaint(&ctx);
                    self.view.open_video(player);
                    if std::mem::take(&mut self.video_attach) {
                        if let Some(path) = self.video_for.clone() {
                            self.view.set_video(path);
                            self.video_from_session = true;
                        }
                    }
                    self.video_job = None;
                }
                Ok(Err(e)) => {
                    // Only the sound opens; the Video tab says why there are no pictures.
                    self.view.chosen = Some(format!("No pictures: {e}"));
                    self.video_job = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(_) => self.video_job = None,
            }
        }
        self.view.video_follow();
        let dt = ctx.input(|i| i.stable_dt);
        // Another playback device chosen in Settings opens once nothing is playing.
        if self.view.devices_changed && !self.view.playing && !self.view.recording {
            self.view.devices_changed = false;
            let was = self.view.sink.as_ref().map(|s| s.rate());
            let next = open_sound();
            // What is open was decoded at the old device's rate, and would play at the wrong speed.
            if self.view.pcm.is_empty() || was == next.as_ref().map(|s| s.rate()) {
                self.view.sink = next;
            } else {
                self.view.chosen = Some(
                    "That device runs at another sample rate. The Waveform editor uses it the next time this window opens.".into(),
                );
            }
        }
        self.view.tick(dt);
        let (w, h) = self.view.size;
        self.view.show_picked_row(w, h);
        self.view.mixer_refresh();
        self.view.sync_meters();
        self.view.sync_keys();
        if let Some(takes) = self.view.takes_done() {
            self.spawn(Job::Takes(takes), &ctx);
        }
        if self.view.taking.is_some() || !self.view.input_levels.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(40));
        }
        // The meters fall back for a moment after a stop.
        if self.view.playing || self.view.board.moving() {
            // As often as a common screen shows it. A screen of 144 or 240 pictures a second gets
            // every second or third one: more is work nobody sees. Out of sight, now and then.
            let hidden = ctx.input(|i| {
                let v = i.viewport();
                v.minimized == Some(true) || v.occluded == Some(true)
            });
            let every = std::time::Duration::from_millis(if hidden { 200 } else { 12 });
            ctx.request_repaint_after(every.saturating_sub(began.elapsed()));
        }
        // A menu that was open takes Escape for itself.
        if !menu_had && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.view.close_dialog();
            self.view.leaving = None;
            self.view.open = None;
            self.view.context = None;
            self.view.auto.clip_points = None;
            self.view.lane.gap = None;
            self.view.small.list = None;
        }
        let size = ctx.content_rect().size();
        self.view.size = (size.x, size.y);
        if let Some(at) = ctx.input(|i| i.pointer.hover_pos()) {
            self.view.pointer_moved(at);
        } else {
            self.view.hint_gone();
        }
        if let Some(wait) = self.view.hint_due() {
            ctx.request_repaint_after(wait);
        }
        if ctx.input(|i| i.pointer.secondary_pressed()) {
            if let Some(at) = pressed_at(&ctx, egui::PointerButton::Secondary) {
                self.view.right_click(size.x, size.y, at);
            }
        }
        if let Some(at) = ctx.input(|i| i.pointer.interact_pos()) {
            let middle = egui::PointerButton::Middle;
            if ctx.input(|i| i.pointer.button_pressed(middle)) {
                self.view.middle_pressed(size.x, size.y, at);
            }
            self.view.middle_dragged(at);
        }
        if ctx.input(|i| i.pointer.button_released(egui::PointerButton::Middle)) {
            self.view.middle_released();
        }
        if ctx.input(|i| i.pointer.primary_down()) {
            if let Some(at) = ctx.input(|i| i.pointer.interact_pos()) {
                if self.view.edge_scroll(size.x, size.y, at, dt) {
                    ctx.request_repaint();
                }
                self.view.pointer_dragged(size.x, size.y, at);
            }
        }
        // A quick tap is pressed and let go within one frame: it is let go after the press is dealt
        // with, further down, or what the press picked up would stay held.
        let (pressed, let_go) =
            ctx.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_released()));
        if let_go && !pressed {
            self.let_go(&ctx);
        }
        let coming: Vec<_> = ctx.input(|i| {
            let all = i.raw.hovered_files.iter();
            all.filter_map(|f| f.path.clone()).collect()
        });
        if !coming.is_empty() {
            let px = ctx.pixels_per_point();
            let at = frame.winit_window().and_then(|w| pointer_over(w, px));
            self.view.incoming = Some((coming, at));
            // No event comes while they move over the window.
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
        let dropped: Vec<std::path::PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        // While files are dragged over the window the system does not say where the pointer is, so
        // the last place known is from before the drag. The first move after the drop is waited for.
        if !dropped.is_empty() {
            let held = self.dropped.take().map_or(Vec::new(), |d| d.0);
            let all = held.into_iter().chain(dropped).collect();
            self.dropped = Some((all, std::time::Instant::now()));
        }
        let moved = ctx.input(|i| {
            let mut all = i.events.iter();
            i.raw.dropped_files.is_empty() && all.any(|e| matches!(e, egui::Event::PointerMoved(_)))
        });
        let waited = std::time::Duration::from_millis(400);
        let ready = |d: &(Vec<_>, std::time::Instant)| moved || d.1.elapsed() > waited;
        let dropped = match self.dropped.take() {
            Some(d) if ready(&d) => d.0,
            wait => {
                if wait.is_some() {
                    ctx.request_repaint_after(std::time::Duration::from_millis(50));
                }
                self.dropped = wait;
                Vec::new()
            }
        };
        let mut at = ctx.input(|i| i.pointer.latest_pos());
        if ctx.input(|i| i.raw.hovered_files.is_empty()) {
            // Let go, or taken away again.
            let known = self.view.incoming.take().and_then(|i| i.1);
            if !dropped.is_empty() {
                at = self.dropped_at.take().or(known).or(at);
            } else if self.dropped.is_some() {
                self.dropped_at = known.or(self.dropped_at);
            } else {
                self.dropped_at = None;
            }
        }
        let took = !dropped.is_empty()
            && at.is_some_and(|a| {
                self.view.cover_dropped(size.x, size.y, a, &dropped)
                    || self.view.library_drop(&dropped, a)
                    || self.view.batch_drop(&dropped, a)
            });
        let files = self.view.dock.rect(size.x, size.y, "files");
        let dropped = if took { Vec::new() } else { dropped };
        let editor = crate::shell::layout(size.x, size.y).editor;
        let on_tracks = at.filter(|a| self.view.on_tracks() && editor.contains(*a));
        let dropped = match on_tracks {
            Some(at) if !dropped.is_empty() => {
                self.drop_on_tracks(dropped, at, &ctx);
                Vec::new()
            }
            _ => dropped,
        };
        for path in dropped {
            // On the Files panel it is listed. On the Multitrack editor an audio file lands on the
            // track under the pointer.
            let place = match at {
                Some(at) if files.contains(at) => Place::List,
                _ => Place::Window,
            };
            self.open_by_kind(&path, place, &ctx);
        }
        if std::mem::take(&mut self.view.want_open) {
            match pick_open() {
                Some(all) => {
                    for path in all {
                        self.open_by_kind(&path, Place::Window, &ctx);
                    }
                }
                None => self.view.chosen = Some("No file picked".into()),
            }
        }
        if std::mem::take(&mut self.view.want_import_files) {
            for path in pick_many().unwrap_or_default() {
                self.open_by_kind(&path, Place::List, &ctx);
            }
        }
        if std::mem::take(&mut self.view.want_import_session) {
            if let Some(path) = pick_project() {
                self.open_by_kind(&path, Place::Window, &ctx);
            }
        }
        if std::mem::take(&mut self.view.want_edit_folder) {
            if let Some(dir) = pick_folder() {
                self.view.write_edit_lists(&dir);
            }
        }
        if std::mem::take(&mut self.view.want_export_folder) {
            let from = self.view.export_from();
            if let Some(dir) = pick_folder_from(from.as_deref()) {
                self.view.export_folder(&dir);
            }
        }
        for path in std::mem::take(&mut self.view.want_added) {
            self.spawn(Job::Audio(path, Place::List), &ctx);
        }
        if let Some(i) = self.view.want_link.take() {
            let old = self.view.files.get(i).and_then(|f| f.path.clone());
            // The same file again is a second try at reading it.
            if let (Some(old), Some(new)) = (old, pick_file()) {
                for (old, new) in self.view.links_with(old, new) {
                    self.view.missing_linked(&old, &new, None);
                    self.spawn(Job::Link(old, new), &ctx);
                }
            }
        }
        if std::mem::take(&mut self.view.want_search) {
            if let Some(dir) = pick_folder() {
                let wanted = self.view.missing_searched_for();
                self.spawn(Job::Search(dir, wanted), &ctx);
            }
        }
        for path in std::mem::take(&mut self.view.want_retry) {
            self.spawn(Job::Link(path.clone(), path), &ctx);
        }
        if std::mem::take(&mut self.view.stop_reading) {
            let n = self.jobs.iter().filter(|j| !j.0).count() + self.view.stop_session_files();
            self.jobs.retain(|j| j.0);
            self.importing = 0;
            self.view.landings.clear();
            self.view.chosen = Some(match n {
                0 => "Nothing was waiting.".into(),
                1 => "Cancelled 1 waiting read.".into(),
                n => format!("Cancelled {n} waiting reads."),
            });
        }
        self.view.reading = self.jobs.iter().filter(|j| !j.0).count() + self.view.waits.len();
        if self.view.mics_poll() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if let Some(want) = self.view.vc.want.take() {
            if let Some(path) = pick_presets(want) {
                self.view.chain_file(want, &path);
            }
        }
        self.view.quickpass_follow();
        if self.view.quickpass_poll() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if let Some(i) = self.view.small.want_pad.take() {
            if let Some(path) = pick_file() {
                self.view.set_pad(i, Some(&path.to_string_lossy()));
            }
        }
        for (i, path) in std::mem::take(&mut self.view.small.sound_pads) {
            self.preview.pad(i, path);
        }
        if let Some((id, files)) = self.view.land_pads() {
            self.preview.stop_pads();
            for (n, path) in files.into_iter().enumerate() {
                let listed = |f: &crate::shell::FileRow| {
                    f.error.is_none() && f.path.as_deref() == Some(path.as_path())
                };
                if self.view.files.iter().any(listed) {
                    self.view.landed(id, n, Some(path));
                } else {
                    self.open_by_kind(&path, Place::Drop(id, n), &ctx);
                }
            }
        }
        if let Some(path) = self.view.small.play_pad.take() {
            if path.exists() {
                self.open_by_kind(&path, Place::Insert { as_track: false }, &ctx);
            } else {
                self.view.chosen = Some(format!("The pad's file is not there: {}", path.display()));
            }
        }
        if std::mem::take(&mut self.view.looks.changed) {
            if let Some(dir) = self.view.settings_dir.clone() {
                let mut all = crate::session::preferences::load_preferences(&dir);
                let (fx, sound) = (!self.view.looks.fx_by_hand, !self.view.looks.sound_by_hand);
                all.insert("audiofx.auto".into(), fx.into());
                all.insert("soundtypes.auto".into(), sound.into());
                if let Err(e) = crate::session::preferences::save_preferences(&dir, all) {
                    self.view.chosen = Some(format!("Auto was not saved: {e}"));
                }
            }
        }
        if std::mem::take(&mut self.view.meta.want_files) {
            if let Some(files) = pick_many() {
                self.view.add_tag_files(&files);
            }
        }
        if std::mem::take(&mut self.view.meta.want_cover) {
            if let Some(path) = pick_picture() {
                self.view.set_cover(&path);
            }
        }
        if std::mem::take(&mut self.view.meta.sets_changed) {
            if let Some(dir) = self.view.settings_dir.clone() {
                let mut all = crate::session::preferences::load_preferences(&dir);
                all.insert(
                    crate::metadata_panel::SETS_KEY.to_string(),
                    self.view.meta.sets_json(),
                );
                if let Err(e) = crate::session::preferences::save_preferences(&dir, all) {
                    self.view.chosen = Some(format!("The tag sets were not saved: {e}"));
                }
            }
        }
        if std::mem::take(&mut self.view.small.pads_changed) {
            if let Some(dir) = self.view.settings_dir.clone() {
                let mut all = crate::session::preferences::load_preferences(&dir);
                all.insert(
                    crate::small_panels::PADS_KEY.to_string(),
                    self.view.pads_json(),
                );
                if let Err(e) = crate::session::preferences::save_preferences(&dir, all) {
                    self.view.chosen = Some(format!("The pads were not saved: {e}"));
                }
            }
        }
        if std::mem::take(&mut self.view.want_batch_files) {
            if let Some(files) = pick_many() {
                self.view.batch_add(files);
            }
        }
        if std::mem::take(&mut self.view.want_batch_folder) {
            if let Some(dir) = pick_folder() {
                self.view.batch_add(vec![dir]);
            }
        }
        if std::mem::take(&mut self.view.want_batch_output) {
            let from = self.view.batch_folder().map(std::path::Path::to_path_buf);
            if let Some(dir) = pick_folder_from(from.as_deref()) {
                self.view.batch_into(&dir);
            }
        }
        self.view.libraries_tick();
        if self.view.fx_tick() {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
        if self.view.poll_pages() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if let Some(want) = self.view.pages.want.take() {
            if let Some(path) = pick_for_page(&want) {
                self.view.page_picked(want, &path);
            }
        }
        #[cfg(feature = "sound")]
        self.hear_surface(&ctx);
        self.view.assistant_tick();
        if let Some(want) = self.view.libs.want.take() {
            self.library_want(want, &ctx);
        }
        if self.view.poll_clearing() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if let Some(soon) = self.view.poll_plugins() {
            ctx.request_repaint_after(soon);
        }
        if let Some(soon) = self.view.chain_wave_tick() {
            ctx.request_repaint_after(soon);
        }
        if self.view.poll_averages() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if self.view.poll_spectrum() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        if self.view.poll_bounce() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if self.view.poll_convert() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if self.view.poll_collect() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if let Some(path) = self.view.want_converted.take() {
            self.open_by_kind(&path, Place::Window, &ctx);
        }
        if self.view.batch_poll() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        self.run_drive(size, &ctx);
        if std::mem::take(&mut self.view.want_import_folder) {
            match pick_folder() {
                Some(dir) => {
                    let files = crate::media::audio_files_in(&dir);
                    if files.is_empty() {
                        self.view.chosen = Some("No audio files in that folder".into());
                    }
                    for path in files {
                        self.open_by_kind(&path, Place::List, &ctx);
                    }
                }
                None => self.view.chosen = Some("No folder picked".into()),
            }
        }
        if let Some(as_track) = self.view.want_insert.take() {
            match pick_file() {
                Some(path) => self.open_by_kind(&path, Place::Insert { as_track }, &ctx),
                None => self.view.chosen = Some("No file picked".into()),
            }
        }
        self.finish_jobs(&ctx);
        self.view.session_files_read();
        if !self.jobs.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if pressed {
            if let Some(at) = pressed_at(&ctx, egui::PointerButton::Primary) {
                self.view.click(size.x, size.y, at);
                // The pointer can be somewhere else by the time a slow frame gets to the press.
                let now = ctx.input(|i| i.pointer.interact_pos());
                if let Some(now) = now.filter(|n| *n != at) {
                    self.view.pointer_dragged(size.x, size.y, now);
                    ctx.request_repaint();
                }
            }
            if let_go {
                self.let_go(&ctx);
            }
        }
        // After the press: both can come in one frame, and the second press comes first.
        if ctx.input(|i| {
            i.pointer
                .button_double_clicked(egui::PointerButton::Primary)
        }) {
            if let Some(at) = ctx.input(|i| i.pointer.interact_pos()) {
                self.view.double_click(size.x, size.y, at);
            }
        }
        // How the window keeps up while playing, for Help > Show Log.
        let now = crate::modal::now_ms();
        let began = std::time::Instant::now();
        self.view
            .perf
            .set_active(self.view.playing || self.view.recording, now);
        self.view.perf.frame(ctx.input(|i| i.time) * 1000.0, now);
        shell::draw_view(&ctx, size.x, size.y, &self.view);
        crate::read_out::tell(&ctx, &mut self.view, size.x, size.y);
        #[cfg(all(feature = "video", not(test)))]
        self.view.video_window(&ctx);
        let took = began.elapsed().as_secs_f64() * 1000.0;
        self.view
            .perf
            .record_draw("The window", took, now + took, now + took);
        #[cfg(all(feature = "video", not(test)))]
        if let Some(t) = self.view.video_timing.take() {
            t.record(&mut self.view.perf, crate::modal::now_ms());
        }
        if let Some(text) = self.view.want_copy.take() {
            ctx.copy_text(text);
        }
        if std::mem::take(&mut self.view.want_shortcuts) {
            if let Some(path) = pick_shortcuts() {
                match std::fs::read_to_string(&path) {
                    Ok(xml) => self.view.import_shortcuts(&xml),
                    Err(e) => self.view.went_wrong(&format!("{}: {e}", path.display())),
                }
            }
        }
        // Counted like the web view's long tasks: anything over 50 ms, while playing.
        let held = frame_began.elapsed().as_secs_f64() * 1000.0;
        if held > 50.0 && (self.view.playing || self.view.recording) {
            self.view
                .perf
                .long_task(frame_start, held, crate::modal::now_ms());
        }
    }
}

/// File > Open: sessions, projects, audio and video, as many as wanted.
#[cfg(feature = "sound")]
fn pick_open() -> Option<Vec<std::path::PathBuf>> {
    const VIDEO: [&str; 6] = ["mp4", "m4v", "mov", "wmv", "avi", "mkv"];
    let audio = crate::codecs::SUPPORTED_EXTENSIONS;
    let mut all = vec!["altaudio"];
    for (_, kinds) in crate::open_others::KINDS {
        // An .xml file is many things: File > Import > Session takes those.
        all.extend(kinds.iter().filter(|k| !k.ends_with("xml")));
    }
    all.extend(audio);
    all.extend(VIDEO.iter().filter(|v| !audio.contains(v)));
    let mut d = rfd::FileDialog::new()
        .set_title("Open")
        .add_filter("Sessions, audio and video files", &all)
        .add_filter("Altered Audio session", &["altaudio"]);
    for (name, kinds) in crate::open_others::KINDS {
        d = d.add_filter(name, kinds);
    }
    d.add_filter("Audio files", audio)
        .add_filter("Video files", &VIDEO)
        .pick_files()
}

#[cfg(not(feature = "sound"))]
fn pick_open() -> Option<Vec<std::path::PathBuf>> {
    None
}

/// File > Import > Session.
#[cfg(feature = "sound")]
fn pick_project() -> Option<std::path::PathBuf> {
    let all: Vec<&str> = crate::open_others::KINDS
        .iter()
        .flat_map(|k| k.1.iter().copied())
        .collect();
    let mut d = rfd::FileDialog::new()
        .set_title("Import Session")
        .add_filter("All session and project files", &all);
    for (name, kinds) in crate::open_others::KINDS {
        d = d.add_filter(name, kinds);
    }
    d.pick_file()
}

#[cfg(not(feature = "sound"))]
fn pick_project() -> Option<std::path::PathBuf> {
    None
}

#[cfg(feature = "sound")]
fn pick_shortcuts() -> Option<std::path::PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Shortcuts", &["xml"])
        .pick_file()
}

#[cfg(not(feature = "sound"))]
fn pick_shortcuts() -> Option<std::path::PathBuf> {
    None
}

#[cfg(feature = "sound")]
fn pick_picture() -> Option<std::path::PathBuf> {
    rfd::FileDialog::new()
        .set_title("Choose Cover Art")
        .add_filter("Pictures", &["jpg", "jpeg", "png"])
        .pick_file()
}
#[cfg(not(feature = "sound"))]
fn pick_picture() -> Option<std::path::PathBuf> {
    None
}

#[cfg(feature = "sound")]
fn pick_many() -> Option<Vec<std::path::PathBuf>> {
    rfd::FileDialog::new()
        .add_filter(
            "Audio files",
            &[
                "wav", "mp3", "flac", "m4a", "aac", "ogg", "opus", "aif", "aiff", "caf",
            ],
        )
        .pick_files()
}

#[cfg(not(feature = "sound"))]
fn pick_many() -> Option<Vec<std::path::PathBuf>> {
    None
}

/// A file for the Voice Chain's presets: where to put them, or where they are.
#[cfg(feature = "sound")]
fn pick_presets(want: crate::chain_panel::Want) -> Option<std::path::PathBuf> {
    use crate::chain_panel::Want;
    let d = rfd::FileDialog::new();
    let pack = ("Altered Audio presets", ["json"]);
    match want {
        Want::Save => d
            .add_filter(pack.0, &pack.1)
            .set_file_name("My Presets.json")
            .save_file(),
        Want::Load => d.add_filter(pack.0, &pack.1).pick_file(),
        Want::Racks => d.add_filter("Effect presets", &["xml"]).pick_file(),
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

/// The system's Open, Save or folder window for a Settings page.
#[cfg(feature = "sound")]
fn pick_for_page(want: &crate::live_pages::Want) -> Option<std::path::PathBuf> {
    use crate::live_pages::Want;
    let d = rfd::FileDialog::new();
    let folder = |title: &str| rfd::FileDialog::new().set_title(title).pick_folder();
    let backup = crate::backup::EXT;
    match want {
        Want::ConnectFolder => folder("Choose the Network Library folder"),
        Want::CreateFolder => folder("Choose an empty folder for a new Network Library"),
        Want::RestoreInto(_) => {
            folder("Choose an empty folder to restore the Network Library into")
        }
        Want::CacheFolder => folder("Choose a folder for working files"),
        Want::SyncFolder => folder("Folder to copy backups into"),
        Want::RestoreExport => d
            .set_title("Choose the Network Library export")
            .add_filter("Network Library export", &["aaelib"])
            .pick_file(),
        Want::SaveBackup => d
            .set_title("Export Settings Backup")
            .set_file_name(format!(
                "settings-{}.{backup}",
                chrono::Local::now().format("%Y-%m-%d")
            ))
            .add_filter("Settings backup", &[backup])
            .save_file(),
        Want::OpenBackup => d
            .set_title("Import Settings Backup")
            .add_filter("Settings backup", &[backup])
            .pick_file(),
        Want::Model(e) => d
            .set_title("Choose the downloaded model file")
            .add_filter(
                "Model files",
                match e {
                    crate::music_remover::Engine::Demucs => &["safetensors"],
                    crate::music_remover::Engine::Mdx => &["onnx"],
                },
            )
            .pick_file(),
        Want::SaveTheme(_) => d
            .set_title("Export Theme")
            .set_file_name("My Theme.aaetheme")
            .add_filter("Altered Audio theme", &["aaetheme"])
            .save_file(),
        Want::OpenTheme => d
            .set_title("Import Theme")
            .add_filter("Altered Audio theme", &["aaetheme", "json"])
            .pick_file(),
        Want::ForEffect(kind) => {
            let (title, name, kinds) = kind.asks();
            d.set_title(title).add_filter(name, kinds).pick_file()
        }
    }
}

#[cfg(not(feature = "sound"))]
fn pick_for_page(_: &crate::live_pages::Want) -> Option<std::path::PathBuf> {
    None
}

#[cfg(feature = "sound")]
fn pick_pictures() -> Option<Vec<std::path::PathBuf>> {
    rfd::FileDialog::new()
        .set_title("Add Pictures")
        .add_filter("Pictures", &["jpg", "jpeg", "png"])
        .pick_files()
}

#[cfg(feature = "sound")]
fn pick_library_art() -> Option<std::path::PathBuf> {
    rfd::FileDialog::new()
        .set_title("Choose the Library's Picture")
        .add_filter("Pictures", &["jpg", "jpeg", "png"])
        .pick_file()
}

#[cfg(feature = "sound")]
fn pick_library_list() -> Option<std::path::PathBuf> {
    rfd::FileDialog::new()
        .set_title("Import Library List")
        .add_filter("Altered Audio library list", &["json"])
        .pick_file()
}

#[cfg(feature = "sound")]
fn save_library_list(text: &str) -> Option<Result<(), String>> {
    let path = rfd::FileDialog::new()
        .set_title("Export Library List")
        .set_file_name("My Libraries.json")
        .add_filter("Altered Audio library list", &["json"])
        .save_file()?;
    Some(std::fs::write(&path, text).map_err(|e| format!("Could not save the list: {e}")))
}

#[cfg(not(feature = "sound"))]
fn pick_pictures() -> Option<Vec<std::path::PathBuf>> {
    None
}

#[cfg(not(feature = "sound"))]
fn pick_library_art() -> Option<std::path::PathBuf> {
    None
}

#[cfg(not(feature = "sound"))]
fn pick_library_list() -> Option<std::path::PathBuf> {
    None
}

#[cfg(not(feature = "sound"))]
fn save_library_list(_: &str) -> Option<Result<(), String>> {
    None
}

/// Asks where to put a text and writes it; None when the person cancelled.
#[cfg(feature = "sound")]
fn save_text(t: &shell::SaveText) -> Option<Result<std::path::PathBuf, String>> {
    let path = rfd::FileDialog::new()
        .set_title("Export Markers and Chapters")
        .set_file_name(format!("{}.{}", t.name, t.ext))
        .add_filter(t.filter, &[t.ext])
        .save_file()?;
    Some(
        std::fs::write(&path, &t.content)
            .map(|()| path.clone())
            .map_err(|e| format!("Could not save {}: {e}", path.display())),
    )
}

#[cfg(not(feature = "sound"))]
fn save_text(_: &shell::SaveText) -> Option<Result<std::path::PathBuf, String>> {
    None
}

#[cfg(feature = "sound")]
fn pick_chain() -> Option<std::path::PathBuf> {
    rfd::FileDialog::new()
        .set_title("Run Process Chain")
        .add_filter("Process chain (.json)", &["json"])
        .pick_file()
}

#[cfg(not(feature = "sound"))]
fn pick_chain() -> Option<std::path::PathBuf> {
    None
}

#[cfg(feature = "sound")]
fn pick_session_file() -> Option<std::path::PathBuf> {
    rfd::FileDialog::new()
        .set_title("Insert Session as Clip")
        .add_filter("Altered Audio session", &["altaudio"])
        .pick_file()
}

#[cfg(not(feature = "sound"))]
fn pick_session_file() -> Option<std::path::PathBuf> {
    None
}

#[cfg(feature = "sound")]
fn pick_sesx(name: &std::path::Path) -> Option<std::path::PathBuf> {
    let path = rfd::FileDialog::new()
        .set_title("Export Multitrack Session (.sesx)")
        .set_file_name(name.to_string_lossy())
        .add_filter("Multitrack session (.sesx)", &["sesx"])
        .save_file()?;
    Some(if path.extension().is_none() {
        path.with_extension("sesx")
    } else {
        path
    })
}

#[cfg(not(feature = "sound"))]
fn pick_sesx(_: &std::path::Path) -> Option<std::path::PathBuf> {
    None
}

#[cfg(feature = "sound")]
fn pick_folder() -> Option<std::path::PathBuf> {
    pick_folder_from(None)
}

#[cfg(feature = "sound")]
fn pick_folder_from(from: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
    let mut d = rfd::FileDialog::new();
    if let Some(from) = from {
        d = d.set_directory(from);
    }
    d.pick_folder()
}

#[cfg(not(feature = "sound"))]
fn pick_folder() -> Option<std::path::PathBuf> {
    None
}

#[cfg(not(feature = "sound"))]
fn pick_folder_from(_: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
    None
}

#[cfg(not(feature = "sound"))]
fn pick_file() -> Option<std::path::PathBuf> {
    None
}

#[cfg(not(feature = "sound"))]
fn pick_presets(_: crate::chain_panel::Want) -> Option<std::path::PathBuf> {
    None
}

/// The window itself on Windows and Linux, for plug-in windows to stay above it. A Mac gives no
/// way to do that from another process.
fn window_handle(frame: &eframe::Frame) -> u64 {
    use eframe::wgpu::rwh::{HasWindowHandle, RawWindowHandle};
    match frame.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => h.hwnd.get() as usize as u64,
        #[allow(clippy::unnecessary_cast)] // 32 bits wide on Windows
        Ok(RawWindowHandle::Xlib(h)) => h.window as u64,
        Ok(RawWindowHandle::Xcb(h)) => u64::from(h.window.get()),
        _ => 0,
    }
}

/// Where the window was when it closed, by the web interface's own rules. The two keep a place
/// each: one counts the window's frame in its size and the other does not.
const PLACE: &str = "window.bounds.native";
const PLACE_WEB: &str = "window.bounds";

/// Puts the window where it was. A screen that is not there any more does not take it along.
fn put_back(w: &winit::window::Window) {
    use crate::window_bounds::{plan_restore, sanitize_bounds, Screen};
    let Some(dir) = crate::ui_switch::settings_dir() else {
        return;
    };
    let all = crate::session::preferences::load_preferences(&dir);
    let saved = [PLACE, PLACE_WEB]
        .iter()
        .find_map(|k| sanitize_bounds(all.get(*k)?));
    let screens: Vec<Screen> = w
        .available_monitors()
        .map(|m| Screen {
            x: m.position().x.into(),
            y: m.position().y.into(),
            width: m.size().width.into(),
            height: m.size().height.into(),
        })
        .collect();
    // The smallest window has to fit the screen, whatever its scaling.
    if let Some(m) = w
        .current_monitor()
        .or_else(|| w.available_monitors().next())
    {
        let points = m.size().to_logical::<f64>(m.scale_factor());
        let least = winit::dpi::LogicalSize::new(
            points.width.min(1024.0),
            (points.height - 60.0).clamp(400.0, 640.0),
        );
        w.set_min_inner_size(Some(least));
    }
    let Some(plan) = plan_restore(saved.as_ref(), &screens) else {
        return;
    };
    let mut size = w.inner_size();
    (size.width, size.height) = (plan.size.0 as u32, plan.size.1 as u32);
    let _ = w.request_inner_size(size);
    if let (Some((x, y)), Ok(mut at)) = (plan.position, w.outer_position()) {
        (at.x, at.y) = (x as i32, y as i32);
        w.set_outer_position(at);
    }
    w.set_maximized(plan.maximized);
}

/// Keeps where the window is. Maximized, it keeps the place it goes back to.
fn keep_place(w: &winit::window::Window) {
    use crate::window_bounds::sanitize_bounds;
    let Some(dir) = crate::ui_switch::settings_dir() else {
        return;
    };
    let mut all = crate::session::preferences::load_preferences(&dir);
    let had = [PLACE, PLACE_WEB].iter().find_map(|k| {
        all.get(*k)
            .filter(|v| sanitize_bounds(v).is_some())
            .cloned()
    });
    // Minimized, it says nowhere sensible.
    if w.is_minimized() == Some(true) {
        return;
    }
    let maximized = w.is_maximized();
    let now = match (maximized, had) {
        (true, Some(mut v)) => {
            v["maximized"] = true.into();
            v
        }
        _ => {
            let (size, at) = (w.inner_size(), w.outer_position().ok());
            let (x, y) = at.map_or((0, 0), |p| (p.x, p.y));
            serde_json::json!({
                "x": x, "y": y, "width": size.width, "height": size.height,
                "maximized": maximized,
            })
        }
    };
    if sanitize_bounds(&now).is_some() {
        all.insert(PLACE.into(), now);
        let _ = crate::session::preferences::save_preferences(&dir, all);
    }
}

fn save_session(req: &shell::SaveRequest) -> Result<crate::session_save::Saved, String> {
    let used = crate::session_save::MediaUse {
        added: &req.added,
        rate: req.rate,
    };
    crate::session_save::save(
        &req.original,
        &req.target,
        &req.tracks,
        &req.master,
        &used,
        req.over,
    )
}

/// What the status line says of a save.
fn say_saved(target: &std::path::Path, saved: &crate::session_save::Saved) -> String {
    let mut said = format!("Saved {}", target.display());
    if saved.had_changed {
        said += ". Something else had changed the file since it was opened: that version is in the Backups folder";
    }
    if !saved.problems.is_empty() {
        said += &format!(", but the app's check found: {}", saved.problems.join("; "));
    }
    said
}

/// Set once there is a window.
static OPENED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `run`, for a program with something else to offer when no window can be opened. A few systems
/// lack a library the window needs, and that ends in a panic before anything is on the screen: it
/// comes back as an error. A panic later on goes its way.
pub fn run_or_say(args: &[String], log: Option<&std::path::Path>) -> Result<(), String> {
    let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(args, log)));
    ran.unwrap_or_else(|p| {
        if OPENED.load(std::sync::atomic::Ordering::Relaxed) {
            std::panic::resume_unwind(p);
        }
        let said = p.downcast_ref::<String>().cloned();
        Err(said
            .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_else(|| "no window could be opened".into()))
    })
}

/// Opens the native interface and stays in it until its window closes. `args` are the program's
/// arguments (`--file`, `--session`); `log` is the file the video playback log goes to, when it is
/// switched on.
pub fn run(args: &[String], log: Option<&std::path::Path>) -> Result<(), String> {
    // Empty, as the app opens. `--demo` shows the made up file, for work on the drawing.
    let mut view = if args.iter().any(|a| a == "--demo") {
        View::demo(Scene::Waveform)
    } else {
        View::empty()
    };
    if let Some(path) = log {
        if let Err(e) = altered_os_video::set_log(Some(path)) {
            eprintln!("{e}");
        }
    }
    // Another window that is open takes the files, and this one has nothing to do.
    let ctx_later = std::sync::Arc::new(std::sync::OnceLock::<egui::Context>::new());
    let mut only = None;
    if let Some(dir) = crate::ui_switch::settings_dir() {
        let wake = ctx_later.clone();
        let wake = move || {
            if let Some(c) = wake.get() {
                c.request_repaint();
            }
        };
        match crate::startup::only_one(&dir, &crate::startup::files_in(args), wake) {
            Ok(None) => return Ok(()),
            Ok(Some(o)) => only = Some(o),
            // Without the folder there is no telling: two windows are better than none.
            Err(e) => eprintln!("{e}"),
        }
    }
    let (tx, opened) = std::sync::mpsc::channel();
    let wake = ctx_later.clone();
    altered_os_open::listen(move |files| {
        let _ = tx.send(files);
        if let Some(c) = wake.get() {
            c.request_repaint();
        }
    });
    if let Some(dir) = crate::ui_switch::settings_dir() {
        crate::startup::look_after(&dir, view.version());
    }
    view.sink = open_sound();
    #[cfg(feature = "sound")]
    {
        view.list_devices = Some(crate::device::list);
        view.ask_audio = Some(crate::device::ASK);
    }
    // Multitrack playback goes through the app's own engine; AAE_OLD_AUDIO=1 keeps the window's
    // first, simpler path, to compare the two.
    #[cfg(feature = "sound")]
    if std::env::var_os("AAE_OLD_AUDIO").is_none() {
        view.engine = Some(crate::engine_audio::EngineAudio::new(
            view.play_files.clone(),
        ));
    }
    view.recorder = open_input();
    // `--file` opens audio in the Waveform editor and `--session` a session file, any number of
    // each. They go the way of files opened later.
    let files = crate::startup::files_in(args);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Altered Audio Editor")
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!(
                    "../../src-tauri/icons/128x128.png"
                ))
                .unwrap_or_default(),
            )
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1024.0, 640.0])
            .with_maximized(true),
        ..Default::default()
    };
    crate::ram::give_back();
    // Temporary audio left by a run that ended badly.
    std::thread::spawn(crate::ram::sweep);
    crate::own_loop::run(
        "Altered Audio Editor (native)",
        options,
        Box::new(move |cc| {
            OPENED.store(true, std::sync::atomic::Ordering::Relaxed);
            theme::install_fonts(&cc.egui_ctx);
            crate::video_gpu::start(cc.wgpu_render_state.as_ref());
            let _ = ctx_later.set(cc.egui_ctx.clone());
            if let Some(w) = cc.winit_window() {
                put_back(w);
            }
            let mut app = App {
                pointer_held: None,
                card_since: None,
                only,
                opened,
                title: String::new(),
                dropped: None,
                dropped_at: None,
                importing: 0,
                view,
                jobs: Vec::new(),
                video_job: None,
                video_for: None,
                listing: None,
                preview: Preview::default(),
                probing: None,
                video_attach: false,
                video_decoders: crate::videoops::decoders(),
                video_from_session: false,
                video_mix: None,
                #[cfg(feature = "sound")]
                wire: None,
                autosaved_at: std::time::Instant::now(),
                placing: Vec::new(),
                placing_asked: false,
                leaving_now: false,
            };
            if app.view.scene == shell::Scene::Empty {
                app.view.begin_blank();
            }
            for f in &files {
                app.open_by_kind(f, Place::Window, &cc.egui_ctx);
            }
            if let Some(dir) = app.view.settings_dir.clone() {
                let ctx = cc.egui_ctx.clone();
                app.view
                    .start_assistant(&dir, move || ctx.request_repaint());
            }
            Ok(Box::new(app))
        }),
    )?;
    // The window's own code says nothing more than this in its log when it cannot be made.
    match OPENED.load(std::sync::atomic::Ordering::Relaxed) {
        true => Ok(()),
        false => Err(crate::own_loop::last_error()),
    }
}
