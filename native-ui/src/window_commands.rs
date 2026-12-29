// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Menu commands that work on the whole window: the playback rows, in and out points, closing with
//! the Save question, new sessions, and the Help pages. The rules are the web interface's
//! (`src/stores/transport.ts`, `src/app/in-out.ts`, `src/app/App.svelte`).

use crate::histories::Unsaved;
use crate::shell::{Scene, Transport, View};

/// What to do once the question about unsaved changes is answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    CloseSession,
    CloseFile,
    CloseAll,
    NewSession,
    /// An open session is brought to the front.
    Bring(u64),
    Exit,
}

pub const CLOSE_PROMPT: &str = "ask:close";
pub const NEW_PROMPT: &str = "prompt:new-session";

/// The Help pages: the only addresses this interface can open, and only when picked. The same as
/// `src/app/links.ts`.
const PAGES: [(&str, &str); 9] = [
    ("Help > The GCRN Website", "https://thegcrn.com/"),
    ("Help > GCRN Plugins", "https://thegcrn.com/aae-plugins/"),
    (
        "Help > Support Altered Audio Editor...",
        "https://paypal.me/scp21",
    ),
    (
        "Help > Altered Audio Editor Github",
        "https://github.com/geekcastradio/altered-audio-editor",
    ),
    (
        "Help > Ask a Question or Share an Idea...",
        "https://github.com/geekcastradio/altered-audio-editor/discussions",
    ),
    (
        "Help > GCRN Community on Discord",
        "https://discord.gg/yAhcfmfevd",
    ),
    (
        "Help > Altered Audio Editor Forum on Discord",
        "https://discord.gg/5BaEzDbCrW",
    ),
    (
        "Help > Altered Audio Editor Discord",
        "https://discord.gg/kamefJd4fD",
    ),
    (
        "Help > Altered Audio: Podcasting Demystified Book",
        "https://www.barnesandnoble.com/w/altered-audio-steve-phillips/1147888459",
    ),
];
const REPORT: &str = "https://github.com/geekcastradio/altered-audio-editor/issues/new/choose";

/// The page a Help row opens.
pub fn page_for(path: &str) -> Option<&'static str> {
    if path == "Help > Report a Problem..." {
        return Some(REPORT);
    }
    PAGES.iter().find(|p| p.0 == path).map(|p| p.1)
}

/// In point at `at`: with no Out, or one at or before it, the selection runs to the end.
pub fn mark_in(sel: Option<(f64, f64)>, at: f64, end: f64) -> Option<(f64, f64)> {
    let a = at.max(0.0);
    let b = sel.filter(|s| s.1 > a).map_or(end, |s| s.1);
    (b > a).then_some((a, b))
}

/// Out point at `at`: with no In, or one at or after it, the selection starts at zero.
pub fn mark_out(sel: Option<(f64, f64)>, at: f64) -> Option<(f64, f64)> {
    let b = at.max(0.0);
    let a = sel.filter(|s| s.0 < b).map_or(0.0, |s| s.0);
    (b > a).then_some((a, b))
}

/// Reads a yes or no from the web interface's saved settings, so both follow one choice.
#[cfg(all(feature = "media", not(test)))]
pub fn app_setting(dir: &std::path::Path, key: &str, otherwise: bool) -> bool {
    crate::session::preferences::load_preferences(dir)
        .get("app.settings")
        .and_then(|s| s.get(key))
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(otherwise)
}

/// Saves a yes or no into the same place, keeping everything else there.
#[cfg(all(feature = "media", not(test)))]
pub fn set_app_setting(dir: &std::path::Path, key: &str, on: bool) -> Result<(), String> {
    let mut all = crate::session::preferences::load_preferences(dir);
    let app = all
        .entry("app.settings".to_string())
        .or_insert_with(|| serde_json::json!({}));
    let Some(app) = app.as_object_mut() else {
        return Err("the saved settings could not be read".into());
    };
    app.insert(key.to_string(), serde_json::Value::Bool(on));
    crate::session::preferences::save_preferences(dir, all).map_err(|e| e.to_string())
}

impl View {
    /// Runs one of these commands. False when it is not one of them.
    pub(crate) fn window_command(&mut self, path: &str, w: f32, h: f32) -> bool {
        if self.panel_command(path) || self.go_command(path, w, h) {
            return true;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.ripple_command(path)
            || self.bounce_command(path)
            || self.arrange_command(path)
            || self.file_rows_command(path)
            || self.recent_command(path)
            || self.workspace_command(path)
            || self.wave_paste_command(path)
            || self.fx_command(path)
            || self.wave_fill_command(path)
        {
            return true;
        }
        if self.board_command(path) {
            return true;
        }
        if self.takes_command(path) || self.small_command(path) {
            return true;
        }
        if self.choice_command(path) {
            return true;
        }
        const PLAY: &str = "Multitrack > Playback and Recording > ";
        if let Some(name) = path.strip_prefix(PLAY) {
            match name {
                "Play / Stop" => self.press(Transport::Play),
                "Play" if self.playing => {}
                "Play" => self.press(Transport::Play),
                "Stop" => self.press(Transport::Stop),
                "Record" | "Stop Recording" => self.press(Transport::Record),
                "Loop Playback" => self.press(Transport::Loop),
                "Skip Selection" => self.toggle_skip(),
                "Return to Start on Stop" => {
                    self.return_on_stop = !self.return_on_stop;
                    self.keep_setting("returnOnStop", self.return_on_stop);
                    self.say_switch("Return to Start on Stop", self.return_on_stop);
                }
                "Stop at End of Selection" => {
                    self.stop_at_selection = !self.stop_at_selection;
                    self.keep_setting("stopAtSelectionEnd", self.stop_at_selection);
                    self.say_switch("Stop at End of Selection", self.stop_at_selection);
                }
                _ => return false,
            }
            return true;
        }
        if let Some(url) = page_for(path) {
            self.want_page = Some(url);
            return true;
        }
        match path {
            "File > New Session..." => self.leave(After::NewSession),
            "File > Close" => self.leave(if self.scene == Scene::Waveform {
                After::CloseFile
            } else {
                After::CloseSession
            }),
            "File > Close Session and its Media" => self.leave(After::CloseSession),
            "File > Close Audio File" => self.leave(After::CloseFile),
            "File > Close All" => self.leave(After::CloseAll),
            "File > Exit" => self.leave(After::Exit),
            "File > Save As..." if self.scene != Scene::Waveform => {
                if self.session_source.is_some() {
                    self.want_save_as = true;
                } else {
                    self.chosen = Some("Open or make a session first".into());
                }
            }
            "File > Save All" => {
                self.save_session();
            }
            "File > Import > Files..." => self.want_import_files = true,
            "File > Import > Session..." => self.want_import_session = true,
            "File > Import > Folder..." => self.want_import_folder = true,
            "View > Switch Between Editors" => {
                let to = if self.scene == Scene::Waveform {
                    "View > Multitrack Editor"
                } else {
                    "View > Waveform Editor"
                };
                self.choose(to, w, h);
            }
            "Window > Minimize" => self.want_minimize = true,
            "Edit > Select > Set In Point" | "Edit > Select > Set Out Point" => {
                let start = path.ends_with("In Point");
                self.mark_point(start);
            }
            "Edit > Select > Clear In Point" | "Edit > Select > Clear Out Point"
                if self.scene == Scene::Waveform =>
            {
                let end = self.wave.length as f64;
                let start = path.ends_with("In Point");
                self.selection = self.selection.and_then(|(a, b)| {
                    let (a, b) = (a.min(b), a.max(b));
                    match start {
                        true => (b < end).then_some((0.0, b)),
                        false => (a > 0.0).then_some((a, end)),
                    }
                });
            }
            "Edit > Select > Playhead to End" if self.scene == Scene::Multitrack => {
                if self.end > self.playhead {
                    self.mt_selection = Some((self.playhead, self.end));
                }
            }
            "Edit > Select > Select All Time" if self.scene == Scene::Multitrack => {
                if self.end > 0.0 {
                    self.mt_selection = Some((0.0, self.end));
                }
            }
            "Edit > Select > Select Current View Time" if self.scene == Scene::Multitrack => {
                let width = crate::multitrack::lane_width(crate::shell::layout(w, h).editor);
                let a = self.mt_view.start.max(0.0);
                self.mt_selection = Some((a, a + width / self.mt_view.pps));
            }
            _ => return false,
        }
        true
    }

    fn say_switch(&mut self, name: &str, on: bool) {
        self.chosen = Some(format!("{name}: {}", if on { "on" } else { "off" }));
    }

    #[allow(unused_variables)]
    fn keep_setting(&mut self, key: &str, on: bool) {
        #[cfg(all(feature = "media", not(test)))]
        if let Some(dir) = self.settings_dir.clone() {
            if let Err(e) = set_app_setting(&dir, key, on) {
                self.chosen = Some(format!("That choice was not saved: {e}"));
            }
        }
    }

    /// Keeps a number among the program's settings.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn keep_number(&mut self, key: &str, v: f64) {
        let mut app = self.saved_value("app.settings");
        if !app.is_object() {
            app = serde_json::json!({});
        }
        app[key] = serde_json::json!(v);
        self.save_value("app.settings", app);
    }

    fn mark_point(&mut self, start: bool) {
        if self.scene == Scene::Waveform {
            let at = f64::from(self.playhead) * f64::from(self.wave.rate.max(1));
            let end = self.wave.length as f64;
            self.selection = if start {
                mark_in(self.selection, at, end)
            } else {
                mark_out(self.selection, at)
            };
        } else {
            let sel = self.mt_selection.map(|(a, b)| (f64::from(a), f64::from(b)));
            let at = f64::from(self.playhead);
            let out = if start {
                mark_in(sel, at, f64::from(self.end))
            } else {
                mark_out(sel, at)
            };
            self.mt_selection = out.map(|(a, b)| (a as f32, b as f32));
        }
    }

    /// Goes on to `after`, asking about unsaved changes and a running recording first.
    pub fn leave(&mut self, after: After) {
        #[cfg(all(feature = "media", not(test)))]
        {
            self.updates.leaving = false;
        }
        self.skipped.clear();
        self.leave_all = None;
        let many = matches!(after, After::CloseAll | After::Exit);
        let edited = (0..self.files.len()).filter(|i| self.file_dirty(*i));
        self.leave_many = many && edited.count() > 1;
        if self.recording {
            self.press(Transport::Record);
        }
        // The take is put in first, so it is part of what is asked about.
        if self.taking.is_some() {
            self.after_take = Some(after);
            return;
        }
        self.leave_next(after);
    }

    /// The next thing leaving this way would lose.
    fn unsaved_for(&self, after: After) -> Option<Unsaved> {
        let session = [Unsaved::Session]
            .into_iter()
            .filter(|_| self.session_dirty());
        let files = (0..self.files.len())
            .filter(|i| self.file_dirty(*i))
            .map(Unsaved::File);
        let mut lost: Box<dyn Iterator<Item = Unsaved> + '_> = match after {
            After::CloseSession => Box::new(session),
            // The one in front is set aside with its changes.
            After::NewSession | After::Bring(_) => return None,
            After::CloseFile => Box::new(
                files.filter(|u| matches!(u, Unsaved::File(i) if Some(*i) == self.closing_file())),
            ),
            After::CloseAll | After::Exit => {
                // The ones behind go first: saving one brings it to the front.
                let aside = self.asides.iter().filter(|a| a.dirty());
                let aside = aside.map(|a| Unsaved::Aside(a.id));
                Box::new(aside.chain(session).chain(files))
            }
        };
        lost.find(|u| !self.skipped.contains(u))
    }

    /// The file File > Close Audio File closes: the row picked in the Files panel, else the open one.
    fn closing_file(&self) -> Option<usize> {
        let picked = self.selected_file.filter(|i| *i < self.files.len());
        picked.or_else(|| self.shown_file())
    }

    pub(crate) fn leave_next(&mut self, after: After) {
        let Some(lost) = self.unsaved_for(after) else {
            // What was not to be saved must not come back as a recovery copy.
            let session = |u: &Unsaved| !matches!(u, Unsaved::File(_));
            if matches!(after, After::Exit) && self.skipped.iter().any(session) {
                self.discard = true;
            }
            self.go_on(after);
            return;
        };
        self.leaving = Some(after);
        if let Some(save) = self.leave_all {
            // Save All and Don't Save Any answer for what is left too.
            return self.answer_leave(if save { "Save" } else { "Don't Save" });
        }
        let name = match lost {
            Unsaved::Session => self.name.clone(),
            Unsaved::File(i) => self.files[i].name.clone(),
            Unsaved::Aside(id) => {
                let a = self.asides.iter().find(|a| a.id == id);
                a.map_or_else(String::new, |a| a.name.clone())
            }
        };
        let key = format!("{CLOSE_PROMPT}:{}:{name}", self.leave_many);
        crate::dialogs::ask(
            &key,
            "Unsaved Changes",
            &format!("Save changes to \"{name}\" before closing it?"),
            if self.leave_many {
                &["Cancel", "Don't Save Any", "Save All", "Don't Save", "Save"]
            } else {
                &["Cancel", "Don't Save", "Save"]
            },
        );
        self.open_prompt(&key);
    }

    pub(crate) fn open_prompt(&mut self, key: &str) {
        self.dialog = Some(key.to_string());
        self.dialog_fields.clear();
        self.select_open = None;
        self.dialog_texts.clear();
        self.text_focus = None;
    }

    /// The answer to the Save question. With Save, the rest waits until the file is written.
    pub fn answer_leave(&mut self, label: &str) {
        self.dialog = None;
        let Some(after) = self.leaving.take() else {
            return;
        };
        let Some(lost) = self.unsaved_for(after) else {
            self.leave_next(after);
            return;
        };
        let label = match label {
            "Save All" => {
                self.leave_all = Some(true);
                "Save"
            }
            "Don't Save Any" => {
                self.leave_all = Some(false);
                "Don't Save"
            }
            other => other,
        };
        match (label, lost) {
            ("Don't Save", _) => {
                self.skipped.push(lost);
                self.leave_next(after);
            }
            ("Save", Unsaved::Session) => {
                self.set_scene(Scene::Multitrack);
                if self.save_session() {
                    self.leaving = Some(after);
                }
            }
            ("Save", Unsaved::Aside(id)) => {
                self.bring_session(id);
                if self.save_session() {
                    self.leaving = Some(after);
                }
            }
            ("Save", Unsaved::File(i)) => {
                self.selected_file = Some(i);
                self.open_file(i);
                self.leaving = Some(after);
                // Over the file it came from when that can be written; otherwise it asks where.
                #[cfg(all(feature = "media", not(test)))]
                if self.save_open_file() {
                    return;
                }
                self.choose("File > Save Audio As...", self.size.0, self.size.1);
            }
            _ => {}
        }
    }

    /// The session was written: whatever waited for that goes on.
    pub fn saved(&mut self) {
        self.session_history_mut().mark_saved();
        if let Some(after) = self.leaving.take() {
            self.leave_next(after);
        }
    }

    /// The whole of the file in front was written out.
    pub fn file_written(&mut self, path: &std::path::Path) {
        let front = self.files.iter().position(|f| f.live);
        if let (Scene::Waveform, Some(i)) = (self.scene, front) {
            // The editor moves to the copy, as in a Save As anywhere: Save writes over that.
            let f = &mut self.files[i];
            f.own = true;
            f.of_session = None;
            if let Some(name) = path.file_name() {
                f.name = name.to_string_lossy().into_owned();
            }
            f.path = Some(path.to_path_buf());
            if let Some(h) = self.file_history_mut(i) {
                h.mark_saved();
            }
            if let Some(after) = self.leaving.take() {
                self.leave_next(after);
            }
        }
    }

    /// The session to open now, if any. One that is open already comes to the front instead.
    pub fn take_wanted_session(&mut self) -> Option<(std::path::PathBuf, bool)> {
        let wanted = self.want_session.take()?;
        if self.taking_blocks() {
            return None;
        }
        if std::mem::take(&mut self.may_replace) {
            self.close_front();
            return Some(wanted);
        }
        if !wanted.1 && self.in_front(&wanted.0) {
            self.set_scene(Scene::Multitrack);
            return None;
        }
        if let Some(id) = self.aside_of(&wanted.0) {
            self.bring_session(id);
            return None;
        }
        Some(wanted)
    }

    fn go_on(&mut self, after: After) {
        self.go_on_to(after);
        self.let_closed_sound_go();
    }

    fn go_on_to(&mut self, after: After) {
        match after {
            After::Bring(id) => self.bring_session(id),
            After::Exit => self.want_exit = true,
            After::CloseSession => {
                self.close_front();
                if self.next_session() {
                    return;
                }
                let open = !self.files.is_empty();
                self.show_after_close(open);
            }
            After::CloseFile => {
                let shown = self.shown_file();
                let closing = self.closing_file();
                if closing.is_some() && shown.is_some() && closing != shown {
                    // Another row than the open file's: the editor stays as it is.
                    self.files.remove(closing.unwrap_or_default());
                    self.selected_file = self.shown_file();
                    return;
                }
                if let Some(i) = closing {
                    self.press(Transport::Stop);
                    self.files.remove(i);
                    self.selected_file = None;
                    self.selection = None;
                    self.wave_doc = None;
                }
                // The closed file's history goes with it, and the session's comes back.
                self.front_session_history();
                let session = self.session_source.is_some();
                if session {
                    self.set_scene(Scene::Multitrack);
                } else {
                    let open = !self.files.is_empty();
                    self.show_after_close(open);
                }
            }
            After::CloseAll => {
                self.asides.clear();
                self.clear_session();
                #[cfg(all(feature = "media", not(test)))]
                self.forget_copies();
                self.files.clear();
                self.selected_file = None;
                self.wave_doc = None;
                self.selection = None;
                self.show_after_close(false);
            }
            #[cfg(all(feature = "media", not(test)))]
            After::NewSession => {
                self.open_modal("File > New Session...");
            }
            #[cfg(not(all(feature = "media", not(test))))]
            After::NewSession => self.ask_text(
                NEW_PROMPT,
                "New Session",
                "Session name",
                "Create",
                "Untitled Session".into(),
            ),
        }
    }

    fn show_after_close(&mut self, files_left: bool) {
        if files_left {
            self.open_file(self.files.len() - 1);
        } else {
            // There is always a session: a blank one takes the place of the last.
            #[cfg(all(feature = "media", not(test)))]
            self.begin_blank();
            #[cfg(not(all(feature = "media", not(test))))]
            self.set_scene(Scene::Empty);
        }
    }

    /// The window as the program opens it: nothing in it, and nothing of the demo either.
    pub fn empty() -> Self {
        let mut v = Self::demo(Scene::Empty);
        v.demo = false;
        v.wave = std::sync::Arc::new(crate::waveedit::wave_data("", &[], 48_000, 2));
        v.clear_session();
        v.files.clear();
        v.selected_file = None;
        v.wave_doc = None;
        v.chosen = None;
        v
    }

    /// Forgets the open session, so nothing of it can reach the next one.
    pub fn clear_session(&mut self) {
        self.press(Transport::Stop);
        // A mix still being made belongs to the session being left.
        #[cfg(all(feature = "media", not(test)))]
        {
            self.bouncing = None;
        }
        self.tracks.clear();
        self.master = Default::default();
        self.media.clear();
        self.media_src.clear();
        self.drop_unused_sound();
        self.start = false;
        self.session_source = None;
        self.save_to = None;
        self.selected_track = None;
        self.selected_clip = None;
        self.picked_markers.clear();
        self.mt_selection = None;
        self.mt_view = Default::default();
        match self.scene {
            Scene::Waveform => self.behind_time = (0.0, 0.0),
            _ => (self.playhead, self.end) = (0.0, 0.0),
        }
        self.name = String::new();
        self.front_session_history();
        self.history.clear(None);
    }
}

#[cfg(all(feature = "media", not(test)))]
impl View {
    /// Starts an empty session called `name`. It has no place of its own until it is saved: its
    /// file is made in the temporary folder, and Save asks where to put it.
    pub fn new_session(&mut self, name: &str) -> Result<(), String> {
        let name = match name.trim() {
            "" => "Untitled Session",
            n => n,
        };
        let rate = self.output_rate().unwrap_or(48_000);
        let dir = std::env::temp_dir().join(format!("aae-new-{}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let made = crate::session::model::Session::new(name, rate);
        let path = dir.join(format!("{}.altaudio", made.id));
        crate::session::file::save(&made, &path, &[]).map_err(|e| e.to_string())?;
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        self.set_aside();
        self.session_source = Some((path, text));
        self.unsaved_new = true;
        self.name = name.to_string();
        self.set_scene(Scene::Multitrack);
        self.history.clear(Some("New Session"));
        self.chosen = Some(format!("Made {name}. Add a track, or drop audio on it."));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_and_out_points_follow_the_web_rules() {
        assert_eq!(mark_in(None, 2.0, 10.0), Some((2.0, 10.0)));
        assert_eq!(mark_in(Some((1.0, 5.0)), 2.0, 10.0), Some((2.0, 5.0)));
        assert_eq!(mark_in(Some((1.0, 5.0)), 6.0, 10.0), Some((6.0, 10.0)));
        assert_eq!(mark_out(None, 4.0), Some((0.0, 4.0)));
        assert_eq!(mark_out(Some((1.0, 5.0)), 3.0), Some((1.0, 3.0)));
        assert_eq!(mark_out(Some((4.0, 5.0)), 3.0), Some((0.0, 3.0)));
        assert_eq!(mark_out(None, 0.0), None);
    }

    #[test]
    fn help_pages_are_the_ones_the_web_interface_opens() {
        let links = include_str!("../../src/app/links.ts");
        for (row, url) in PAGES.iter().chain([&("report", REPORT)]) {
            assert!(url.starts_with("https://"), "{row}");
            assert!(links.contains(&format!("\"{url}\"")), "{row}: {url}");
        }
        assert_eq!(page_for("Help > Nothing"), None);
    }
}
