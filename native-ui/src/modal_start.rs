// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! New Session, New Audio File, Save as Session Template and Recording Options.

use crate::form::Face;
use crate::form::Form;
use crate::modal::{foot, Foot, Kind};
use crate::session_start::TemplateEntry;
use crate::shell::View;
use crate::theme::*;

const RATES: [u32; 6] = [22_050, 32_000, 44_100, 48_000, 88_200, 96_000];
const DEPTHS: [(u16, &str); 3] = [(16, "16-bit"), (24, "24-bit"), (32, "32-bit float")];
const NAMES: f32 = 90.0;

pub(crate) fn rate_name(r: u32) -> String {
    let digits = r.to_string();
    let (thousands, rest) = digits.split_at(digits.len().saturating_sub(3));
    format!("{thousands},{rest} Hz")
}

fn depth_name(d: u16) -> &'static str {
    DEPTHS.iter().find(|x| x.0 == d).map_or("24-bit", |x| x.1)
}

fn rates() -> Vec<(String, String)> {
    let row = |r: &u32| (rate_name(*r), format!("rate:{r}"));
    RATES.iter().map(row).collect()
}

fn depths() -> Vec<(String, String)> {
    let row = |d: &(u16, &str)| (d.1.to_string(), format!("depth:{}", d.0));
    DEPTHS.iter().map(row).collect()
}

/// The dialogs here.
#[derive(Clone, Debug)]
pub enum Start {
    Session(NewSession),
    Audio(NewAudio),
    Template(String),
    Record(crate::recording::RecordOptions),
    Convert(crate::convert_dialog::Convert),
}

#[derive(Clone, Debug)]
pub struct NewSession {
    name: String,
    folder: String,
    templates: Vec<TemplateEntry>,
    template: Option<usize>,
    /// Delete was pressed once: the next press does it.
    sure: bool,
    rate: u32,
    depth: u16,
    mono: bool,
    error: String,
}

#[derive(Clone, Debug)]
pub struct NewAudio {
    name: String,
    rate: u32,
    channels: u16,
    depth: u16,
}

/// Where the web interface keeps what was last picked in the two dialogs.
const NEW_AUDIO: &str = "newAudio.defaults";
const NEW_SESSION: &str = "newSession.defaults";

/// Documents/Altered Audio/Sessions, where new sessions go until another folder is picked.
fn sessions_folder() -> Option<String> {
    let docs = dirs::document_dir().or_else(|| Some(dirs::home_dir()?.join("Documents")))?;
    let dir = docs.join("Altered Audio").join("Sessions");
    Some(dir.to_string_lossy().into_owned())
}

/// The first "`base` N" with no folder of that name in `folder` yet.
fn next_free_name(folder: &str, base: &str, made: usize) -> String {
    let at = std::path::Path::new(folder);
    (1..10_000)
        .map(|n| format!("{base} {n}"))
        .find(|name| !folder.is_empty() && !at.join(name).exists())
        .unwrap_or_else(|| format!("{base} {made}"))
}

impl NewSession {
    /// Deletes the chosen template, at the second press. Sessions made from it are not affected.
    fn delete_template(&mut self) {
        if !std::mem::replace(&mut self.sure, true) {
            return;
        }
        self.sure = false;
        let Some(i) = self.template.filter(|i| *i < self.templates.len()) else {
            return;
        };
        if let Err(e) = std::fs::remove_file(&self.templates[i].path) {
            self.error = format!("Could not delete the template: {e}");
            return;
        }
        self.templates.remove(i);
        self.template = None;
        self.error.clear();
    }

    fn body(&self, f: &mut Form) {
        let b = f.row("Name", NAMES);
        f.search(b, &self.name, "Untitled Session", "words:name");
        let mut b = f.row("Folder", NAMES);
        let browse = b.with_min_x(b.right() - 82.0);
        b.set_right(browse.left() - 6.0);
        f.button(browse, "Browse...", true, "browse");
        f.search(
            b,
            &self.folder,
            "Choose later, when you first save",
            "words:folder",
        );
        let mut b = f.row("Template", NAMES);
        let bin = b.with_min_x(b.right() - 104.0);
        b.set_right(bin.left() - 6.0);
        let label = if self.sure { "Click again" } else { "Delete" };
        f.small_button(bin, label, self.template.is_some(), "untemplate");
        let chosen = self.template.and_then(|i| self.templates.get(i));
        let shown = chosen.map_or("None (six empty tracks)", |t| t.name.as_str());
        f.pick(b, shown, true, "list:template");
        let free = chosen.is_none();
        let b = f.row("Sample rate", NAMES);
        f.pick(b, &rate_name(self.rate), free, "list:rate");
        let b = f.row("Bit depth", NAMES);
        f.pick(b, depth_name(self.depth), free, "list:depth");
        let b = f.row("Mix", NAMES);
        f.pick(
            b,
            if self.mono { "Mono" } else { "Stereo" },
            free,
            "list:mix",
        );
        if let Some(t) = chosen {
            let s = |n: usize| if n == 1 { "" } else { "s" };
            let clips = if t.clips > 0 {
                format!(", {} clip{}", t.clips, s(t.clips))
            } else {
                String::new()
            };
            let note = format!(
                "{}: {} track{}{clips}, {}. {} The template sets the rate, depth and mix.",
                t.name,
                t.tracks,
                s(t.tracks),
                rate_name(t.sample_rate),
                t.description
            );
            f.para(&note, TEXT_DIM);
        }
        let name = self.name.trim();
        if self.folder.trim().is_empty() {
            f.para(
                "No folder: the session stays unsaved until you save it.",
                TEXT_DIM,
            );
        } else {
            let path = std::path::Path::new(self.folder.trim()).join(if name.is_empty() {
                "..."
            } else {
                name
            });
            f.para(&format!("Saved as {}", path.display()), TEXT_DIM);
        }
        if !self.error.is_empty() {
            f.para(&self.error, TEXT);
        }
    }
}

impl Start {
    pub(crate) fn title(&self) -> &'static str {
        match self {
            Start::Session(_) => "New Session",
            Start::Audio(_) => "New Audio File",
            Start::Template(_) => "Save as Session Template",
            Start::Record(_) => "Recording Options",
            Start::Convert(_) => "Sample Settings",
        }
    }

    pub(crate) fn width(&self) -> f32 {
        match self {
            Start::Session(_) => 500.0,
            Start::Record(_) => 460.0,
            Start::Audio(_) => 440.0,
            Start::Template(_) | Start::Convert(_) => 380.0,
        }
    }

    pub(crate) fn body(&self, f: &mut Form) {
        match self {
            Start::Session(s) => s.body(f),
            Start::Convert(c) => c.body(f),
            Start::Audio(a) => {
                let b = f.stack("Name", 0.0, f.width());
                f.search(b, &a.name, "Name", "words:name");
                f.gap(58.0);
                let third = (f.width() - 20.0) / 3.0;
                let ch = if a.channels == 1 { "Mono" } else { "Stereo" };
                let b = f.stack("Sample rate", 0.0, third);
                f.pick(b, &rate_name(a.rate), true, "list:rate");
                let b = f.stack("Channels", third + 10.0, third);
                f.pick(b, ch, true, "list:channels");
                let b = f.stack("Bit depth", (third + 10.0) * 2.0, third);
                f.pick(b, depth_name(a.depth), true, "list:depth");
                f.gap(58.0);
                f.para(
                    "The file starts empty. Paste audio into it, then use Save Audio As to choose where it goes.",
                    TEXT_DIM,
                );
            }
            Start::Template(name) => {
                f.ask("Template name", name, "words:name");
            }
            Start::Record(o) => {
                // A line with its words before and after a small field.
                let line = |f: &mut Form, before: &str, value: String, after: &str, act: &str| {
                    let wide = crate::form::measure(before, FONT_SIZE, false) + 6.0;
                    let b = f.at(0.0, wide, 26.0);
                    f.text(b, before, FONT_SIZE, TEXT, Face::Plain);
                    let b = f.at(wide, 72.0, 26.0);
                    f.field(b, &value, act);
                    let b = f.at(wide + 78.0, 140.0, 26.0);
                    f.text(b, after, FONT_SIZE, TEXT, Face::Plain);
                    f.y += 30.0;
                };
                f.boxed("Latency offset", |f| {
                    let now = o.offset_ms.to_string();
                    line(f, "Trim from each take", now, "ms", "number:offset");
                    f.para("Takes can land slightly late against the music or other tracks. To find the number: record a clap or a click track through your mic, zoom in, and measure how far the recorded clap sits after the original. Most USB interfaces land between 5 and 30 ms.", TEXT_DIM);
                    f.y -= 6.0;
                });
                f.boxed("Punch-in", |f| {
                    let b = f.at(0.0, f.width(), 18.0);
                    let words = "With a time selection, record only into the selection";
                    f.tick(b, o.punch, words, "punch");
                    f.y += 22.0;
                    let now = o.preroll_sec.to_string();
                    line(f, "Play before it", now, "seconds", "number:preroll");
                    let b = f.at(0.0, f.width(), 18.0);
                    let words = "Replace what was in the selection on the recorded tracks";
                    f.tick(b, o.replace, words, "replace");
                    f.y += 22.0;
                    f.para("Recording stops by itself at the end of the selection. Without a time selection, recording works as usual from the playhead.", TEXT_DIM);
                    f.y -= 6.0;
                });
                f.boxed("Before Record", |f| {
                    let now = o.keep_sec.to_string();
                    line(f, "Keep the last", now, "seconds", "number:keep");
                    f.para("While a track is armed, the last seconds of its input stay in memory: 0 is off, 30 is the most. Press Record and they are saved at the front of the take, hidden. Drag the clip's left edge out to hear them.", TEXT_DIM);
                    f.y -= 6.0;
                });
            }
        }
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        let (label, on) = match self {
            Start::Session(s) => ("OK", !s.name.trim().is_empty()),
            Start::Audio(a) => ("OK", !a.name.trim().is_empty()),
            Start::Template(n) => ("OK", !n.trim().is_empty()),
            Start::Record(_) => ("OK", true),
            Start::Convert(_) => ("OK", true),
        };
        vec![
            foot("Cancel", "close"),
            foot(label, "apply").when(on).main(),
        ]
    }

    pub(crate) fn list(&self, which: &str) -> Vec<(String, String)> {
        let two = |a: &str, x: &str, b: &str, y: &str| {
            vec![
                (a.to_string(), x.to_string()),
                (b.to_string(), y.to_string()),
            ]
        };
        if let Start::Convert(c) = self {
            return c.list(which);
        }
        match (which, self) {
            ("rate", _) => rates(),
            ("depth", _) => depths(),
            ("channels", _) => two("Mono", "channels:1", "Stereo", "channels:2"),
            ("mix", _) => two("Stereo", "mix:stereo", "Mono", "mix:mono"),
            ("template", Start::Session(s)) => {
                let mut rows = vec![("None (six empty tracks)".to_string(), "template:".into())];
                let named =
                    |(i, t): (usize, &TemplateEntry)| (t.name.clone(), format!("template:{i}"));
                rows.extend(s.templates.iter().enumerate().map(named));
                rows
            }
            _ => Vec::new(),
        }
    }

    pub(crate) fn typed(&mut self, what: &str, text: &str) {
        match (what, self) {
            ("name", Start::Session(s)) => s.name = text.to_string(),
            ("folder", Start::Session(s)) => s.folder = text.to_string(),
            ("name", Start::Audio(a)) => a.name = text.to_string(),
            ("name", Start::Template(n)) => *n = text.to_string(),
            ("offset", Start::Record(o)) => {
                o.offset_ms = text
                    .trim()
                    .parse::<f64>()
                    .map_or(0.0, |v| v.clamp(0.0, 1000.0));
            }
            ("keep", Start::Record(o)) => {
                o.keep_sec = text
                    .trim()
                    .parse::<f64>()
                    .map_or(0.0, |v| v.clamp(0.0, 30.0).round());
            }
            ("preroll", Start::Record(o)) => {
                o.preroll_sec = text
                    .trim()
                    .parse::<f64>()
                    .map_or(0.0, |v| v.clamp(0.0, 10.0));
            }
            _ => {}
        }
    }

    fn choose(&mut self, what: &str, rest: &str) {
        if let Start::Convert(c) = self {
            return c.choose(what, rest);
        }
        match (what, self) {
            ("rate", Start::Session(s)) => s.rate = rest.parse().unwrap_or(s.rate),
            ("depth", Start::Session(s)) => s.depth = rest.parse().unwrap_or(s.depth),
            ("mix", Start::Session(s)) => s.mono = rest == "mono",
            ("template", Start::Session(s)) => (s.template, s.sure) = (rest.parse().ok(), false),
            ("untemplate", Start::Session(s)) => s.delete_template(),
            ("rate", Start::Audio(a)) => a.rate = rest.parse().unwrap_or(a.rate),
            ("depth", Start::Audio(a)) => a.depth = rest.parse().unwrap_or(a.depth),
            ("channels", Start::Audio(a)) => a.channels = rest.parse().unwrap_or(a.channels),
            ("punch", Start::Record(o)) => o.punch = !o.punch,
            ("replace", Start::Record(o)) => o.replace = !o.replace,
            _ => {}
        }
    }
}

impl View {
    /// The folder session templates are kept in, beside the other settings.
    fn templates_dir(&self) -> Option<std::path::PathBuf> {
        self.settings_dir.as_ref().map(|d| d.join("templates"))
    }

    /// The dialog for a menu item, when it is one of these.
    pub(crate) fn start_dialog(&mut self, path: &str) -> Option<Kind> {
        let start = match path {
            "File > New Session..." => {
                let templates = self.templates_dir().map_or_else(Vec::new, |d| {
                    crate::template_starters::seed_in(&d);
                    crate::session_start::list_in(&d)
                });
                let last = self.saved_value(NEW_SESSION);
                let num = |k: &str, or: u64| last[k].as_u64().unwrap_or(or);
                let folder = match last["folder"].as_str() {
                    Some(f) => f.to_string(),
                    None => sessions_folder().unwrap_or_default(),
                };
                let used = last["template"].as_str();
                self.new_sessions += 1;
                Start::Session(NewSession {
                    name: next_free_name(&folder, "Untitled Session", self.new_sessions),
                    folder,
                    template: templates
                        .iter()
                        .position(|t| used.is_some_and(|u| t.path == std::path::Path::new(u))),
                    templates,
                    sure: false,
                    rate: num("sampleRate", 48_000) as u32,
                    depth: num("bitDepth", 32) as _,
                    mono: last["mono"] == true,
                    error: String::new(),
                })
            }
            "File > New Audio File..." => {
                let last = self.saved_value(NEW_AUDIO);
                let num = |k: &str, or: u32| last[k].as_u64().map_or(or, |n| n as u32);
                Start::Audio(NewAudio {
                    name: format!("Untitled {}", self.new_files + 1),
                    rate: num("sampleRate", self.session_rate.max(1)),
                    channels: num("channels", 2).clamp(1, 2) as u16,
                    depth: num("bitDepth", 32) as u16,
                })
            }
            "File > Save as Session Template..." => Start::Template(self.name.clone()),
            "Multitrack > Playback and Recording > Recording Options..." => {
                Start::Record(self.record_options())
            }
            _ => return None,
        };
        Some(Kind::Start(start))
    }

    pub(crate) fn start_act(&mut self, what: &str, rest: &str) {
        let Some(Kind::Start(s)) = self.modal.as_mut().map(|m| &mut m.kind) else {
            return;
        };
        if what == "browse" {
            self.want_new_folder = true;
            return;
        }
        if what != "apply" {
            return s.choose(what, rest);
        }
        match s.clone() {
            Start::Session(n) => match self.build_session(&n) {
                Ok(()) => {
                    self.close_modal();
                    let template = n.template.and_then(|i| n.templates.get(i));
                    self.save_value(
                        NEW_SESSION,
                        serde_json::json!({
                            "folder": n.folder.trim(),
                            "template": template.map(|t| &t.path),
                            "sampleRate": n.rate, "bitDepth": n.depth, "mono": n.mono
                        }),
                    );
                }
                Err(e) => {
                    if let Some(Kind::Start(Start::Session(s))) =
                        self.modal.as_mut().map(|m| &mut m.kind)
                    {
                        s.error = e;
                    }
                }
            },
            Start::Audio(a) => {
                let record = self.record_after_new;
                self.close_modal();
                self.save_value(
                    NEW_AUDIO,
                    serde_json::json!({
                        "sampleRate": a.rate, "channels": a.channels, "bitDepth": a.depth
                    }),
                );
                self.new_files += 1;
                let name = a.name.trim().to_string();
                let channels = usize::from(a.channels);
                let wave = crate::waveedit::wave_data(&name, &[], a.rate, channels);
                self.add_file(wave);
                if record {
                    self.press(crate::shell::Transport::Record);
                }
            }
            Start::Template(name) => {
                self.close_modal();
                self.chosen = Some(match self.save_template(&name) {
                    Ok(said) => said,
                    Err(e) => e,
                });
            }
            Start::Convert(c) => {
                self.close_modal();
                self.start_convert(c);
            }
            Start::Record(o) => {
                self.close_modal();
                self.save_value(
                    "record.options",
                    serde_json::json!({
                        "offsetMs": o.offset_ms,
                        "punch": o.punch,
                        "prerollSec": o.preroll_sec,
                        "replace": o.replace,
                        "keepSec": o.keep_sec,
                    }),
                );
            }
        }
    }

    fn save_template(&mut self, name: &str) -> Result<String, String> {
        let dir = self.templates_dir().ok_or("No settings folder.")?;
        let session = self.session_now()?;
        let t = crate::session_start::save_in(&dir, name.trim(), "", &session)?;
        let clips = if t.clips > 0 {
            format!(", {} clips", t.clips)
        } else {
            String::new()
        };
        Ok(format!(
            "Saved the template \"{}\": {} tracks{clips}. Pick it in File > New Session.",
            t.name, t.tracks
        ))
    }

    /// The folder picked for the new session.
    pub fn new_session_folder(&mut self, dir: &std::path::Path) {
        if let Some(Kind::Start(Start::Session(s))) = self.modal.as_mut().map(|m| &mut m.kind) {
            s.folder = dir.to_string_lossy().into_owned();
        }
    }

    /// Makes the session the dialog describes and shows it.
    fn build_session(&mut self, n: &NewSession) -> Result<(), String> {
        let name = n.name.trim();
        let name = if name.is_empty() {
            "Untitled Session"
        } else {
            name
        };
        let made = match n.template.and_then(|i| n.templates.get(i)) {
            Some(t) => crate::session_start::session_from(&t.path, name)?,
            None => {
                let mut s = crate::session_start::fresh_session(name.to_string(), n.rate);
                s.bit_depth = n.depth;
                if n.mono {
                    s.master.channels = crate::session::model::ChannelLayout::Mono;
                }
                s
            }
        };
        let folder = n.folder.trim();
        let (path, temporary) = if folder.is_empty() {
            let dir = std::env::temp_dir().join(format!("aae-new-{}", std::process::id()));
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            (dir.join(format!("{}.altaudio", made.id)), true)
        } else {
            let dir = std::path::Path::new(folder).join(name);
            std::fs::create_dir_all(&dir)
                .map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
            let target = dir.join(format!("{name}.altaudio"));
            if target.exists() {
                return Err(format!(
                    "{} already exists. Pick another name or folder.",
                    target.display()
                ));
            }
            (target, false)
        };
        crate::session::file::save(&made, &path, &[]).map_err(|e| e.to_string())?;
        // The window loads it as it loads any session, so a template's clips bring their audio.
        self.chosen = Some(format!("Made {name}."));
        self.want_session = Some((path, temporary));
        Ok(())
    }
}
