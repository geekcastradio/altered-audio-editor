// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Dialogs with results of their own: ones that measure, list what they found and act on it. Each
//! is described with a `Form`, so what is drawn is what a press finds, in the frame every dialog of
//! the web page has. Long work runs beside the window, with its share shown and a Cancel button.

use crate::form::{Face, Form};
use crate::shell::{r, View, P};
use crate::theme::*;
use egui::{pos2, Color32, Pos2, Rect};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc};

/// The id the panels' typing and lists use for the open dialog.
pub const ID: &str = "modal";
const TITLE: Color32 = Color32::from_rgb(26, 26, 30);
const BAR: Color32 = Color32::from_rgb(198, 199, 206);

/// What the finished work does to the window.
pub type Done = Box<dyn FnOnce(&mut View) + Send>;

/// The time now, in milliseconds as the web page counts them.
pub fn now_ms() -> f64 {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    t.map_or(0.0, |d| d.as_millis() as f64)
}

/// Handed to the work: where it says how far it is, and hears that it is to stop.
#[derive(Clone, Default)]
pub struct Told {
    share: Arc<AtomicU32>,
    pub stop: Arc<AtomicBool>,
}

impl Told {
    pub fn share(&self, v: f32) {
        self.share
            .store((v.clamp(0.0, 1.0) * 1e6) as u32, Ordering::Relaxed);
    }
    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

pub struct Job {
    told: Told,
    done: mpsc::Receiver<Done>,
}

impl Job {
    pub fn share(&self) -> f32 {
        self.told.share.load(Ordering::Relaxed) as f32 / 1e6
    }
}

pub enum Kind {
    Match(crate::modal_match::Match),
    Analysis(crate::modal_analysis::Analysis),
    MatchEq(crate::modal_mics::MatchEq),
    MicMix(crate::modal_mics::MicMix),
    Bleed(crate::modal_mics::Bleed),
    Isolated(crate::modal_mics::Lone),
    Guide(crate::modal_help::Guide),
    Keys(crate::modal_help::Keys),
    About(crate::modal_help::About),
    Log,
    Add(crate::modal_add::AddTracks),
    Start(crate::modal_start::Start),
    Color(crate::clip_rows::ClipColor),
    Bands(crate::bands::Bands),
    Duck(crate::duck::Duck),
    Restore(crate::restore::Restore),
    Tempo(crate::tempo_acts::TempoBox),
    Roll(Box<crate::piano_roll::Roll>),
    Effects(crate::plug::Picker),
    Plugins(crate::plug::Manager),
    Tags(crate::file_tags::FileTags),
    Mask(crate::mask::MaskBox),
    Newer(crate::updates::Newer),
    Split(crate::music_split::Split),
    Music(crate::find_music::FindMusic),
    Work(crate::wave_work::Work),
    Pitch(crate::pitch_box::Pitch),
    Controllers(crate::surface::Panel),
    EditLists(crate::edit_lists_box::EditLists),
    Export(Box<crate::export_box::ExportBox>),
    Output(Box<crate::batch_output::Output>),
    Publish(Box<crate::publish_box::Publish>),
    Loudness(crate::loudness_box::Check),
    Many(crate::export_many::Many),
    Quick(Box<crate::quick_box::Quick>),
    Pair(crate::color_pair::Pair),
    Shared(crate::shared_box::Shared),
    Markers(crate::chapters_export::Markers),
    Welcome(crate::welcome_box::Welcome),
    Recover(crate::startup::Recover),
    Late(crate::late_box::Late),
    Missing(crate::missing_box::Missing),
}

pub struct Modal {
    pub kind: Kind,
    pub job: Option<Job>,
}

impl std::fmt::Debug for Modal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Modal")
    }
}

/// One button at the bottom.
pub struct Foot {
    pub label: String,
    pub act: String,
    pub on: bool,
    pub main: bool,
}

pub fn foot(label: &str, act: &str) -> Foot {
    Foot {
        label: label.into(),
        act: act.into(),
        on: true,
        main: false,
    }
}

impl Foot {
    pub fn main(mut self) -> Self {
        self.main = true;
        self
    }
    pub fn when(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
}

impl Modal {
    pub fn of(kind: Kind) -> Self {
        Self { kind, job: None }
    }

    pub(crate) fn title(&self) -> &'static str {
        match &self.kind {
            Kind::Match(_) => "Loudness Match",
            Kind::Analysis(_) => "Analysis",
            Kind::MatchEq(_) => "Match EQ",
            Kind::MicMix(_) => "Auto Mic Mix",
            Kind::Bleed(_) => "Reduce Bleed",
            Kind::Isolated(_) => "Find Isolated Short Clips",
            Kind::Guide(_) => "User Guide",
            Kind::Keys(_) => "Keyboard Shortcuts",
            Kind::About(_) => "About Altered Audio Editor",
            Kind::Log => "Log",
            Kind::Add(_) => "Add Tracks",
            Kind::Start(s) => s.title(),
            Kind::Color(c) => c.title(),
            Kind::Bands(_) => "Split into Frequency Bands",
            Kind::Duck(_) => "Duck Music Under Voice",
            Kind::Restore(_) => "Restore From Backup",
            Kind::Tags(_) => "File Tags",
            Kind::Split(_) => "Remove Music",
            Kind::Music(_) => "Find Music",
            Kind::Work(_) => "Working",
            Kind::Pitch(_) => "Pitch Tune and Curve",
            Kind::Controllers(_) => "Controllers",
            Kind::EditLists(_) => "Export Edit Lists",
            Kind::Export(e) => e.title(),
            Kind::Output(o) => o.title(),
            Kind::Publish(_) => "Publish Package",
            Kind::Loudness(_) => "Check Loudness",
            Kind::Many(m) => m.title(),
            Kind::Quick(q) => q.title(),
            Kind::Pair(p) => p.title(),
            Kind::Shared(s) => s.title(),
            Kind::Markers(_) => "Export Markers and Chapters",
            Kind::Welcome(w) => w.title(),
            Kind::Recover(_) => "Recover unsaved work?",
            Kind::Late(_) => crate::session::late_starts::TITLE,
            Kind::Missing(_) => "Files Not Found",
            Kind::Newer(_) => "An Update Is Available",
            Kind::Mask(_) => "Mask to Frequency Range",
            Kind::Tempo(_) => "Tempo and Time Signature",
            Kind::Roll(_) => "Edit Notes",
            Kind::Effects(_) => "Add an Effect to the Voice Chain",
            Kind::Plugins(_) => "Plug-in Manager",
        }
    }

    fn width(&self) -> f32 {
        match &self.kind {
            Kind::Match(_) => 560.0,
            Kind::Analysis(_) => 620.0,
            Kind::MatchEq(_) => 440.0,
            Kind::MicMix(_) => 480.0,
            Kind::Bleed(_) => 500.0,
            Kind::Isolated(_) => 560.0,
            Kind::Guide(_) => 900.0,
            Kind::Keys(_) => 760.0,
            Kind::About(_) => 500.0,
            Kind::Log => 640.0,
            Kind::Add(_) => 400.0,
            Kind::Start(s) => s.width(),
            Kind::Color(_) => 330.0,
            Kind::Bands(_) | Kind::Pitch(_) => 460.0,
            Kind::Duck(_) => 560.0,
            Kind::Controllers(_) => 640.0,
            Kind::EditLists(_) => 500.0,
            Kind::Export(e) => e.width(),
            Kind::Output(o) => o.width(),
            Kind::Quick(q) => q.width(),
            Kind::Pair(_) => 340.0,
            Kind::Shared(_) => 460.0,
            Kind::Markers(_) => 520.0,
            Kind::Welcome(_) => 480.0,
            Kind::Recover(_) | Kind::Late(_) => 460.0,
            Kind::Missing(_) => 680.0,
            Kind::Publish(_) => 560.0,
            Kind::Loudness(_) | Kind::Many(_) => 440.0,
            Kind::Restore(_) => 560.0,
            Kind::Tags(_) | Kind::Mask(_) | Kind::Work(_) => 420.0,
            Kind::Newer(_) => 720.0,
            Kind::Split(_) | Kind::Music(_) => 560.0,
            Kind::Tempo(_) => 340.0,
            Kind::Roll(_) => 1100.0,
            Kind::Effects(_) => 680.0,
            Kind::Plugins(_) => 820.0,
        }
    }

    pub fn share(&self) -> Option<f32> {
        self.job.as_ref().map(Job::share)
    }

    fn body(&self, view: &View, f: &mut Form) {
        match &self.kind {
            Kind::Match(m) => m.body(self.share(), f),
            Kind::Analysis(a) => a.body(self.share(), f),
            Kind::MatchEq(m) => m.body(self.share(), view, f),
            Kind::MicMix(m) => m.body(self.share(), f),
            Kind::Bleed(b) => b.body(self.share(), f),
            Kind::Isolated(l) => l.body(f),
            Kind::Guide(g) => g.body(view, f),
            Kind::Keys(k) => k.body(view, f),
            Kind::About(a) => a.body(view, f),
            Kind::Log => crate::modal_help::log_body(view, f),
            Kind::Add(a) => a.body(view, f),
            Kind::Start(s) => s.body(f),
            Kind::Color(c) => c.body(f),
            Kind::Bands(b) => b.body(f),
            Kind::Duck(d) => d.body(f),
            Kind::Restore(d) => d.body(f),
            Kind::Tags(d) => d.body(f),
            Kind::Newer(d) => d.body(f),
            Kind::Split(d) => d.body(self.share(), f),
            Kind::Music(d) => d.body(self.share(), f),
            Kind::Mask(d) => d.body(self.job.is_some(), f),
            Kind::Pitch(d) => d.body(f),
            Kind::Controllers(d) => d.body(view, f),
            Kind::EditLists(d) => d.body(self.share(), f),
            Kind::Export(d) => d.body(self.share(), f),
            Kind::Output(o) => o.body(f),
            Kind::Publish(d) => d.body(self.share(), f),
            Kind::Loudness(d) => d.body(self.share(), f),
            Kind::Many(d) => d.body(self.share(), f),
            Kind::Quick(d) => d.body(view, self.share(), f),
            Kind::Pair(d) => d.body(f),
            Kind::Shared(d) => d.body(f),
            Kind::Markers(d) => d.body(view, f),
            Kind::Welcome(d) => d.body(f),
            Kind::Recover(d) => d.body(f),
            Kind::Late(d) => d.body(f),
            Kind::Missing(d) => d.body(view, f),
            Kind::Work(d) => d.body(self.share().unwrap_or(1.0), f),
            Kind::Tempo(d) => d.body(f),
            Kind::Roll(d) => d.body(f),
            Kind::Effects(p) => p.body(f),
            Kind::Plugins(p) => p.body(self.share(), f),
        }
    }

    fn feet(&self, view: &View) -> Vec<Foot> {
        if let Kind::Quick(q) = &self.kind {
            return q.feet(view, self.job.is_some());
        }
        if self.job.is_some() {
            return vec![foot("Cancel", "stop")];
        }
        match &self.kind {
            Kind::Match(m) => m.feet(),
            Kind::Analysis(a) => a.feet(),
            Kind::MatchEq(m) => m.feet(),
            Kind::MicMix(m) => m.feet(),
            Kind::Bleed(b) => b.feet(),
            Kind::Isolated(l) => l.feet(),
            Kind::Guide(_) => vec![foot("Close", "close")],
            Kind::Keys(_) => Vec::new(),
            Kind::About(a) => a.feet(),
            Kind::Log => crate::modal_help::log_feet(),
            Kind::Add(_) => crate::modal_add::AddTracks::feet(),
            Kind::Start(s) => s.feet(),
            Kind::Color(c) => c.feet(),
            Kind::Bands(b) => b.feet(),
            Kind::Duck(d) => d.feet(),
            Kind::Restore(d) => d.feet(),
            Kind::Tags(d) => d.feet(),
            Kind::Newer(d) => d.feet(),
            Kind::Split(d) => d.feet(),
            Kind::Music(d) => d.feet(),
            Kind::Mask(_) => crate::mask::MaskBox::feet(),
            Kind::Work(_) => crate::wave_work::Work::feet(),
            Kind::Pitch(d) => d.feet(),
            Kind::Controllers(_) => crate::surface::Panel::feet(),
            Kind::EditLists(d) => d.feet(),
            Kind::Export(d) => d.feet(),
            Kind::Output(o) => o.feet(),
            Kind::Publish(d) => d.feet(),
            Kind::Loudness(d) => d.feet(),
            Kind::Many(d) => d.feet(),
            Kind::Quick(d) => d.feet(view, false),
            Kind::Pair(d) => d.feet(),
            Kind::Shared(d) => d.feet(),
            Kind::Markers(d) => d.feet(),
            Kind::Welcome(d) => d.feet(),
            Kind::Recover(_) => crate::startup::Recover::feet(),
            Kind::Late(_) => crate::late_box::Late::feet(),
            Kind::Missing(d) => d.feet(),
            Kind::Tempo(_) => crate::tempo_acts::TempoBox::feet(),
            // It draws its own, beside what it says.
            Kind::Roll(_) => Vec::new(),
            Kind::Effects(p) => p.feet(),
            Kind::Plugins(p) => p.feet(),
        }
    }
}

/// Where the open dialog and its parts are.
pub struct Placed {
    pub outer: Rect,
    pub inside: Rect,
    pub body: Form,
    pub feet: Form,
    pub close: Rect,
}

/// The progress bar of a dialog that is working, and the words under it.
pub fn working(f: &mut Form, share: f32, what: &str) {
    let b = f.at(0.0, f.width(), 6.0);
    f.bar(b, share);
    f.y += 16.0;
    let left = match time_left(share) {
        Some(t) => format!("   {t}"),
        None => String::new(),
    };
    f.para(
        &format!("{what}... {}%{left}", (share * 100.0).round() as i32),
        TEXT_DIM,
    );
}

/// How long work still takes, from how long its share took so far. Nothing until that can be told.
/// There is one such work at a time: a share that goes back is a new one.
pub fn time_left(share: f32) -> Option<String> {
    static WORK: std::sync::Mutex<Option<(std::time::Instant, f32)>> = std::sync::Mutex::new(None);
    let mut work = WORK.lock().ok()?;
    let (since, _) = match *work {
        Some(w) if share >= w.1 => w,
        _ => (std::time::Instant::now(), share),
    };
    *work = Some((since, share));
    left_after(since.elapsed().as_secs_f32(), share)
}

pub(crate) fn left_after(took: f32, share: f32) -> Option<String> {
    if took < 2.0 || !(0.02..1.0).contains(&share) {
        return None;
    }
    let left = took * (1.0 - share) / share;
    Some(match left.round() as u32 {
        s if s < 5 => "A few seconds left".to_string(),
        s if s < 60 => format!("About {} seconds left", s.div_ceil(5) * 5),
        s if s < 90 => "About a minute left".to_string(),
        s if s < 3600 => format!("About {} minutes left", (s + 30) / 60),
        s => format!("About {:.1} hours left", s as f32 / 3600.0),
    })
}

impl View {
    /// Opens the dialog of a menu item that has one here. False when it has not.
    pub(crate) fn open_modal(&mut self, path: &str) -> bool {
        if self.open_pitch(path) {
            return true;
        }
        if let Some(k) = self.start_dialog(path) {
            self.close_modal();
            self.dialog = None;
            self.modal = Some(Modal { kind: k, job: None });
            return true;
        }
        if let Some(q) = self.quick_dialog(path) {
            let Some(k) = q else { return true };
            self.close_modal();
            self.dialog = None;
            self.modal = Some(Modal::of(k));
            if path == "Effects > Amplitude > Normalize..." {
                self.modal_act("measure");
            }
            return true;
        }
        let kind = match path {
            crate::modal_add::PATH => Kind::Add(Default::default()),
            // Without a file it can convert, it says why; no other box opens in its place.
            "File > Convert Sample Type..." => match self.convert_dialog() {
                Some(k) => k,
                None => return true,
            },
            crate::chapters_export::KEY => match self.markers_box() {
                Some(k) => k,
                None => return true,
            },
            "Effects > Loudness Match..." => match self.new_match() {
                Some(m) => Kind::Match(m),
                None => return true,
            },
            _ => match crate::modal_analysis::Analysis::for_item(path) {
                Some(a) => Kind::Analysis(a),
                None if View::help_dialog(path).is_some() => {
                    let Some(k) = View::help_dialog(path) else {
                        return false;
                    };
                    k
                }
                None => match self.mic_dialog(path) {
                    Some(Some(k)) => k,
                    Some(None) => return true,
                    None => return false,
                },
            },
        };
        self.close_modal();
        self.dialog = None;
        // The guide and the shortcuts open with the cursor in their search box.
        let search = matches!(kind, Kind::Guide(_) | Kind::Keys(_));
        self.modal = Some(Modal { kind, job: None });
        if search {
            self.small.typing = Some((ID, "words:query".into(), String::new(), false));
        }
        if path == "Effects > Loudness Match..." || path.starts_with("Analysis > ") {
            self.modal_act("measure");
        }
        true
    }

    /// Closed by the person without an answer: what waited for a save does not go on.
    pub(crate) fn dismiss_modal(&mut self) {
        if matches!(self.modal.as_ref().map(|m| &m.kind), Some(Kind::Export(_))) {
            self.leaving = None;
        }
        self.close_modal();
    }

    pub fn close_modal(&mut self) {
        self.surface_stop();
        self.record_after_new = false;
        self.modal_met = false;
        if matches!(self.modal.as_ref().map(|m| &m.kind), Some(Kind::Welcome(_))) {
            self.welcome_seen();
        }
        if let Some(j) = self.modal.take().and_then(|m| m.job) {
            j.told.stop.store(true, Ordering::Relaxed);
        }
        self.small.scroll.retain(|k, _| !k.starts_with(ID));
        if self.small.typing.as_ref().is_some_and(|t| t.0 == ID) {
            self.small.typing = None;
        }
        if self.small.list.as_ref().is_some_and(|l| l.0 == ID) {
            self.small.list = None;
        }
    }

    pub fn modal_placed(&self, w: f32, h: f32) -> Option<Placed> {
        let m = self.modal.as_ref()?;
        let wide = m.width().min(w * 0.94);
        // Keyboard Shortcuts is a table from edge to edge, with its own search and buttons.
        if matches!(m.kind, Kind::Keys(_)) {
            let (wide, high) = (760f32.min(w * 0.92), 600f32.min(h * 0.86));
            let (x, y) = (((w - wide) / 2.0).round(), ((h - high) / 2.0).round());
            let outer = r(x, y, x + wide, y + high);
            let typing = self.small.typing.as_ref().filter(|t| t.0 == ID);
            let mut body = Form::dialog(outer, 0.0, typing.map(|t| (t.1.clone(), t.2.clone())));
            m.body(self, &mut body);
            return Some(Placed {
                outer,
                inside: outer,
                body,
                feet: Form::dialog(outer, 0.0, None),
                close: r(x + wide - 36.0, y + 8.0, x + wide - 15.0, y + 30.0),
            });
        }
        let typing = self
            .small
            .typing
            .as_ref()
            .filter(|t| t.0 == ID)
            .map(|t| (t.1.clone(), t.2.clone()));
        if let Kind::Roll(d) = &m.kind {
            let outer = crate::piano_roll::outer(w, h);
            let inside = crate::piano_roll::inside(outer);
            let mut body = Form::dialog(inside, 0.0, typing);
            d.body(&mut body);
            let under = r(
                inside.min.x,
                outer.max.y - 37.0,
                inside.max.x,
                outer.max.y - 13.0,
            );
            let mut feet = Form::dialog(under, 0.0, None);
            d.feet(&mut feet);
            return Some(Placed {
                outer,
                inside,
                body,
                feet,
                close: r(
                    outer.max.x - 36.0,
                    outer.min.y + 8.0,
                    outer.max.x - 15.0,
                    outer.min.y + 34.0,
                ),
            });
        }
        let mut probe = Form::dialog(r(0.0, 0.0, wide - 30.0, 10_000.0), 0.0, None);
        m.body(self, &mut probe);
        let long = probe.y;
        let most = h * 0.94 - 51.0 - 41.0;
        let high = long.min(most);
        let all = 51.0 + high + 41.0;
        let (x, y) = (((w - wide) / 2.0).round(), ((h - all) / 2.0).round());
        let outer = r(x, y, x + wide, y + all);
        let inside = r(x + 15.0, y + 51.0, x + wide - 15.0, y + 51.0 + high);
        let scroll = self
            .small
            .scroll
            .get(ID)
            .copied()
            .unwrap_or(0.0)
            .min((long - high).max(0.0));
        let mut body = Form::dialog(inside, scroll, typing);
        m.body(self, &mut body);
        let mut feet = Form::dialog(
            r(x + 15.0, y + all - 41.0, x + wide - 15.0, y + all - 15.0),
            0.0,
            None,
        );
        let mut right = x + wide - 15.0;
        for b in m.feet(self).iter().rev() {
            let bw = (b.label.chars().count() as f32 * 5.45 + 26.0).max(76.0);
            let at = r(right - bw, y + all - 41.0, right, y + all - 15.0);
            if b.main {
                feet.main_button(at, &b.label, b.on, &b.act);
            } else {
                feet.button(at, &b.label, b.on, &b.act);
            }
            right -= bw + 8.0;
        }
        Some(Placed {
            outer,
            inside,
            body,
            feet,
            close: r(x + wide - 36.0, y + 8.0, x + wide - 15.0, y + 34.0),
        })
    }

    /// A press while a dialog is open. False when none is.
    pub(crate) fn modal_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let Some(p) = self.modal_placed(w, h) else {
            return false;
        };
        if self.small.list.is_some() {
            return self.small_pressed(w, h, at);
        }
        if !p.close.contains(at) && self.roll_pressed(at) {
            return true;
        }
        let busy = self.modal.as_ref().is_some_and(|m| m.job.is_some());
        if p.close.contains(at) || !p.outer.contains(at) {
            if !busy {
                self.dismiss_modal();
            }
            return true;
        }
        if let Some(act) = p.feet.hit(at) {
            self.modal_act(&act);
            return true;
        }
        let Some(act) = p.body.hit(at).filter(|_| p.inside.contains(at)) else {
            return true;
        };
        if ["number:", "words:", "area:"]
            .iter()
            .any(|k| act.starts_with(k))
        {
            let now = p.body.field_text(&act);
            self.modal_first = Some((act.clone(), now.clone()));
            self.small.typing = Some((ID, act, now, true));
            return true;
        }
        if act.starts_with("slide:") {
            self.small.slide = p.body.under(at);
            self.small.slide_act = Some(act);
            self.small_slide(at);
            return true;
        }
        match (act.strip_prefix("list:"), p.body.under(at)) {
            (Some(which), Some(from)) => {
                let rows = self.modal_list(which);
                self.small.list = Some((ID, from, rows));
            }
            _ => self.modal_act(&act),
        }
        true
    }

    pub(crate) fn modal_wheel(&mut self, w: f32, h: f32, at: Pos2, lines: f32) -> bool {
        if self.roll_wheel(at, lines / 40.0) {
            return true;
        }
        let Some(p) = self.modal_placed(w, h) else {
            return false;
        };
        if let Some(pane) = p.body.panes.iter().find(|x| x.rect.contains(at)) {
            let s = self.small.scroll.entry(pane.id.clone()).or_default();
            *s = (*s - lines).clamp(0.0, pane.most);
            return true;
        }
        let most = (p.body.most() - 8.0).max(0.0);
        let s = self.small.scroll.entry(ID.to_string()).or_default();
        *s = (*s - lines).clamp(0.0, most);
        true
    }

    fn modal_list(&self, which: &str) -> Vec<(String, String)> {
        match self.modal.as_ref().map(|m| &m.kind) {
            Some(Kind::Match(m)) => m.list(which),
            Some(Kind::Add(_)) => crate::modal_add::AddTracks::list(),
            Some(Kind::Start(s)) => s.list(which),
            Some(Kind::MatchEq(m)) => m.list(which),
            Some(Kind::MicMix(m)) => m.list(which),
            Some(Kind::Bleed(b)) => b.list(which),
            Some(Kind::Split(d)) => d.list(which),
            Some(Kind::Music(_)) => crate::find_music::FindMusic::list(which),
            Some(Kind::Roll(_)) => crate::piano_roll::Roll::list(which),
            Some(Kind::Pitch(_)) => crate::pitch_box::Pitch::list(which),
            Some(Kind::Controllers(_)) => self.surface_list(),
            Some(Kind::EditLists(_)) => crate::edit_lists_box::EditLists::list(which),
            Some(Kind::Export(d)) => d.list(which),
            Some(Kind::Output(o)) => o.list(which),
            Some(Kind::Publish(d)) => d.list(which),
            Some(Kind::Loudness(d)) => d.list(which),
            Some(Kind::Quick(d)) => d.list(which, self),
            Some(Kind::Markers(_)) => crate::chapters_export::Markers::list(),
            _ => Vec::new(),
        }
    }

    /// Does what a button, a list's row or a tick of the open dialog asks for.
    pub fn modal_act(&mut self, act: &str) {
        let (what, rest) = act.split_once(':').unwrap_or((act, ""));
        match what {
            "close" => return self.dismiss_modal(),
            "stop" => {
                if let Some(j) = self.modal.as_ref().and_then(|m| m.job.as_ref()) {
                    j.told.stop.store(true, Ordering::Relaxed);
                    if matches!(self.modal.as_ref().map(|m| &m.kind), Some(Kind::Plugins(_))) {
                        crate::plugins::stop_scan();
                    }
                    if let Some(Kind::Split(d)) = self.modal.as_ref().map(|m| &m.kind) {
                        d.stop();
                    }
                }
                return;
            }
            _ => {}
        }
        match self.modal.as_ref().map(|m| &m.kind) {
            Some(Kind::Match(_)) => self.match_act(what, rest),
            Some(Kind::Analysis(_)) => self.analysis_act(what, rest),
            Some(Kind::Guide(_) | Kind::Keys(_) | Kind::About(_) | Kind::Log) => {
                self.help_act(what, rest);
            }
            Some(Kind::Add(_)) => self.add_act(what, rest),
            Some(Kind::Start(_)) => self.start_act(what, rest),
            Some(Kind::Color(_)) => self.color_act(what, rest),
            Some(Kind::Bands(_)) => self.bands_act(what),
            Some(Kind::Duck(_)) => self.duck_act(what, rest),
            Some(Kind::Restore(_)) => self.restore_act(what, rest),
            Some(Kind::Tags(_)) => self.tags_act(what),
            Some(Kind::Newer(_)) => self.update_act(what),
            Some(Kind::Split(_)) => self.split_act(what, rest),
            Some(Kind::Music(_)) => self.music_act(what, rest),
            Some(Kind::Mask(_)) => self.mask_act(what),
            Some(Kind::Pitch(_)) => self.pitch_act(what, rest),
            Some(Kind::Controllers(_)) => self.surface_act(what, rest),
            Some(Kind::EditLists(_)) => self.edit_lists_act(what, rest),
            Some(Kind::Export(_)) => self.export_act(what, rest),
            Some(Kind::Output(_)) => self.output_act(what, rest),
            Some(Kind::Publish(_)) => self.publish_act(what, rest),
            Some(Kind::Loudness(_)) => self.loudness_act(what, rest),
            Some(Kind::Many(_)) => self.many_go(),
            Some(Kind::Quick(_)) => self.quick_box_act(what, rest),
            Some(Kind::Pair(_)) => self.pair_act(what, rest),
            Some(Kind::Shared(_)) => self.shared_act(what, rest),
            Some(Kind::Markers(_)) => self.chapters_act(what, rest),
            Some(Kind::Welcome(_)) => self.welcome_act(what),
            Some(Kind::Recover(_)) => self.recover_act(what),
            Some(Kind::Late(_)) => self.late_act(what),
            Some(Kind::Missing(_)) => self.missing_act(what, rest),
            Some(Kind::Tempo(_)) => self.tempo_applied(),
            Some(Kind::Roll(_)) => self.roll_act(what, rest),
            Some(Kind::Effects(_) | Kind::Plugins(_)) => self.plug_act(what, rest),
            Some(_) => self.mics_act(what, rest),
            None => {}
        }
    }

    /// A field of the open dialog was typed in.
    pub fn modal_typed(&mut self, what: &str, text: &str) {
        if what == "words:query" {
            return self.help_searched(text);
        }
        if what == "words:find" {
            return self.plug_typed(text);
        }
        if matches!(what, "words:low" | "words:high") {
            return self.pair_typed(what, text);
        }
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(Kind::Match(m)) => m.typed(what, text),
            Some(Kind::Add(a)) => a.typed(what.trim_start_matches("words:"), text),
            Some(Kind::Start(s)) => {
                let what = what
                    .trim_start_matches("words:")
                    .trim_start_matches("number:");
                s.typed(what, text);
            }
            Some(Kind::Isolated(l)) => l.typed(what, text),
            Some(Kind::Color(c)) => c.typed(text),
            Some(Kind::Bands(b)) => b.typed(text),
            Some(Kind::EditLists(b)) => b.typed(text),
            Some(Kind::Export(d)) => d.typed(what, text),
            Some(Kind::Output(o)) => o.typed(what, text),
            Some(Kind::Publish(d)) => d.typed(what, text),
            Some(Kind::Quick(q)) => q.typed(what.trim_start_matches("number:"), text),
            Some(Kind::Mask(m)) => m.typed(what.trim_start_matches("number:"), text),
            Some(Kind::Tempo(t)) => t.typed(what.trim_start_matches("words:"), text),
            Some(Kind::Roll(r)) => r.typed(
                what.trim_start_matches("words:")
                    .trim_start_matches("number:"),
                text,
            ),
            Some(Kind::Tags(t)) => t.typed(what.trim_start_matches("words:"), text),
            _ => {}
        }
    }

    /// The search box of a help dialog has the keys: Escape closes the dialog, as in the web page.
    pub fn searching(&self) -> bool {
        let t = self.small.typing.as_ref();
        t.is_some_and(|t| t.0 == ID && t.1 == "words:query")
    }

    /// A dialog that has just opened: its first field is ready for typing, with all of it picked,
    /// as in the web interface. One that starts with something else waits for a press.
    fn modal_first_field(&mut self) {
        // Edit Notes opens with nothing to type in: its keys are for the notes.
        if self.modal.is_none() || self.modal_met || self.roll_open() {
            return;
        }
        self.modal_met = true;
        let (w, h) = self.size;
        let Some(act) = self.modal_placed(w, h).and_then(|p| p.body.first_control()) else {
            return;
        };
        let words = ["number:", "words:", "area:"];
        if self.small.typing.is_none() && words.iter().any(|k| act.starts_with(k)) {
            let now = self
                .modal_placed(w, h)
                .map_or(String::new(), |p| p.body.field_text(&act));
            self.modal_first = Some((act.clone(), now.clone()));
            self.small.typing = Some((ID, act, now, true));
        }
    }

    /// Enter in a field of the open dialog is its main button, in the ones where the web
    /// interface has it so.
    pub fn modal_enter(&mut self) {
        let waits = match self.modal.as_ref().map(|m| &m.kind) {
            Some(
                Kind::Match(_)
                | Kind::MatchEq(_)
                | Kind::MicMix(_)
                | Kind::Bleed(_)
                | Kind::Split(_)
                | Kind::Restore(_)
                | Kind::Loudness(_)
                | Kind::Markers(_)
                | Kind::Pitch(_)
                | Kind::Tags(_)
                | Kind::Color(_)
                | Kind::Shared(_)
                | Kind::Log
                | Kind::Guide(_)
                | Kind::Keys(_)
                | Kind::Roll(_)
                | Kind::Controllers(_)
                | Kind::Plugins(_),
            )
            | None => true,
            Some(Kind::Start(s)) => matches!(s, crate::modal_start::Start::Record(_)),
            _ => false,
        };
        if !waits {
            self.modal_key(true);
        }
    }

    /// Enter or Escape with the dialog open and nothing being typed.
    pub fn modal_key(&mut self, enter: bool) {
        if self.modal.as_ref().is_some_and(|m| m.job.is_none()) && self.export_key(enter) {
            return;
        }
        if !enter && self.roll_open() {
            return self.roll_done();
        }
        if enter {
            let main = self
                .modal
                .as_ref()
                .filter(|m| m.job.is_none())
                .and_then(|m| m.feet(self).into_iter().find(|f| f.main && f.on));
            if let Some(f) = main {
                self.modal_act(&f.act);
            }
            return;
        }
        if !enter && self.modal.as_ref().is_some_and(|m| m.job.is_none()) {
            self.close_modal();
        }
    }

    /// Runs `work` beside the window for the open dialog. What it gives back is done to the window
    /// when it ends, unless the dialog was closed.
    pub fn modal_work(&mut self, work: impl FnOnce(&Told) -> Done + Send + 'static) {
        let Some(m) = self.modal.as_mut() else { return };
        if m.job.is_some() {
            return;
        }
        let told = Told::default();
        let (send, done) = mpsc::channel();
        let mine = told.clone();
        std::thread::spawn(move || {
            let _ = send.send(work(&mine));
        });
        m.job = Some(Job { told, done });
    }

    /// Once a frame: takes in work that ended. True while some is running.
    pub fn modal_tick(&mut self) -> bool {
        self.save_next_tick();
        self.modal_first_field();
        let panel = self.match_panel_tick();
        let analysis = self.analysis_panel_tick();
        self.modal_job() || panel || analysis
    }

    /// Takes in the open dialog's work when it has ended. True while some is running.
    pub(crate) fn modal_job(&mut self) -> bool {
        let Some(m) = self.modal.as_mut() else {
            return false;
        };
        let Some(j) = &m.job else { return false };
        match j.done.try_recv() {
            Ok(done) => {
                m.job = None;
                done(self);
                self.modal.as_ref().is_some_and(|m| m.job.is_some())
            }
            Err(mpsc::TryRecvError::Empty) => true,
            Err(mpsc::TryRecvError::Disconnected) => {
                m.job = None;
                self.chosen = Some("That could not be finished".into());
                false
            }
        }
    }

    /// The session's channel of work: a span in session samples when time is selected.
    pub(crate) fn selected_span(&self, rate: u32) -> Option<(u64, u64)> {
        let (a, b) = self.mt_selection?;
        let at = |v: f32| (f64::from(v.max(0.0)) * f64::from(rate)).round() as u64;
        let (a, b) = (at(a.min(b)), at(a.max(b)));
        (b > a).then_some((a, b))
    }
}

pub(crate) fn draw(p: &P, w: f32, h: f32, view: &View) {
    let (Some(m), Some(at)) = (&view.modal, view.modal_placed(w, h)) else {
        return;
    };
    p.rect(r(0.0, 0.0, w, h), Color32::from_black_alpha(128));
    let shade = if m.job.is_some() {
        TITLE.gamma_multiply(0.5)
    } else {
        TITLE
    };
    frame(p, at.outer, m.title(), at.close, shade);
    at.body.draw_in(p, at.inside.expand(1.0));
    if let Kind::Roll(d) = &m.kind {
        d.draw(p, at.inside);
    }
    at.feet.draw_in(p, at.feet.body.expand(1.0));
    view.draw_bars(p, &view.scroll_bars(w, h));
}

/// The frame every box has: its ground, its title and the cross that closes it.
pub(crate) fn frame(p: &P, o: Rect, title: &str, close: Rect, shade: Color32) {
    p.p.rect_filled(o, 5.0, SURFACE_2);
    p.p.rect_filled(
        r(o.min.x + 1.0, o.min.y + 1.0, o.max.x - 1.0, o.min.y + 41.0),
        egui::CornerRadius {
            nw: 4,
            ne: 4,
            sw: 0,
            se: 0,
        },
        BAR,
    );
    p.outline_round(o, BORDER_STRONG, 5.0);
    p.p.text(
        pos2(o.min.x + 15.0, o.min.y + 21.0),
        egui::Align2::LEFT_CENTER,
        crate::lang::tr(title),
        egui::FontId::new(14.0, semibold()),
        TITLE,
    );
    p.text_center(close.center().x, close.center().y, "\u{d7}", 18.0, shade);
}

/// A name and value in a table's cells, right-aligned numbers after a left-aligned name.
pub fn cells(f: &mut Form, cols: &[f32], texts: &[&str], colour: Color32, high: f32) {
    let mut x = 0.0;
    for (i, (w, t)) in cols.iter().zip(texts).enumerate() {
        let b = f.at(x + 8.0, w - 16.0, high);
        if i == 0 {
            f.text(b, t, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        } else {
            f.text_right(b, t, FONT_SIZE_SMALL, colour, Face::Number);
        }
        x += w;
    }
    f.y += high;
}
