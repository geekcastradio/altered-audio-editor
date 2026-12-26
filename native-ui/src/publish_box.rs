// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! File > Publish Package: the episode's title, description and numbers, where the folder goes,
//! and the audio's format and loudness. `package.rs` makes the folder, beside the window.

use std::path::PathBuf;

use serde_json::json;

use crate::export::loudness::LoudnessReport;
use crate::export::mixdown::{MixdownRequest, Normalize};
use crate::export_box::scan_rows;
use crate::export_run::{encoder_format, MixJob};
use crate::form::{Face, Form};
use crate::format_fields::{self as fields, Parts};
use crate::loudness_check::Target;
use crate::modal::{foot, working, Foot, Kind, Modal};
use crate::output_format::{self as of, Kind as Format, OutputFormat, Src, DEFAULT_FORMAT};
use crate::package::{slug_of, PublishRequest};
use crate::publish::{episode_problems, EpisodeInfo, EpisodeType, DESCRIPTION_MAX};
use crate::shell::{Scene, View};
use crate::theme::*;

pub const PATH: &str = "File > Publish Package...";
/// Where both interfaces keep the last choices.
const KEPT: &str = "publish.package";
const SAME: &str = "Session";
const TYPES: [(EpisodeType, &str); 3] = [
    (EpisodeType::Full, "Full episode"),
    (EpisodeType::Trailer, "Trailer"),
    (EpisodeType::Bonus, "Bonus"),
];

#[derive(Clone, Debug)]
pub struct Publish {
    pub episode: EpisodeInfo,
    season: String,
    number: String,
    pub folder: String,
    pub format: OutputFormat,
    normalize: String,
    targets: Vec<Target>,
    chapters: usize,
    ads: usize,
    src: Src,
    scan: String,
    report: Option<LoudnessReport>,
    replace: bool,
    failed: Option<String>,
    doing: &'static str,
}

impl Publish {
    fn problems(&self) -> Vec<String> {
        episode_problems(&self.episode)
    }

    fn ready(&self) -> bool {
        self.problems().is_empty() && !self.folder.trim().is_empty()
    }

    fn goal(&self) -> Option<&Target> {
        self.targets.iter().find(|t| t.id == self.normalize)
    }

    fn audio_name(&self) -> String {
        let slug = slug_of(&self.episode.title);
        format!("{slug}.{}", self.format.kind.as_str())
    }

    /// The package's own folder.
    fn place(&self) -> PathBuf {
        PathBuf::from(self.folder.trim()).join(slug_of(&self.episode.title))
    }

    fn mono(&self) -> bool {
        match self.format.channels {
            Some(c) => c == 1,
            None => self.src.channels == 1.0,
        }
    }

    /// Escape: the question about an episode that is there goes first.
    pub(crate) fn back(&mut self) -> bool {
        std::mem::take(&mut self.replace)
    }

    pub(crate) fn body(&self, share: Option<f32>, f: &mut Form) {
        if self.replace {
            let slug = slug_of(&self.episode.title);
            let name = self.audio_name();
            return f.para(
                &format!("{slug} already has {name}. The package will replace it and its files."),
                TEXT,
            );
        }
        let free = share.is_none();
        let on = |act: &'static str| if free { act } else { "none" };
        f.section("EPISODE", |f| {
            let b = f.row("Title", 72.0);
            f.field(b, &self.episode.title, on("words:title"));
            let b = f.at(0.0, f.width(), 16.0);
            f.text(b, "Description", FONT_SIZE, TEXT_DIM, Face::Plain);
            f.y += 21.0;
            let b = f.at(0.0, f.width(), 78.0);
            f.area(b, &self.episode.description, on("area:description"));
            f.y += 80.0;
            let n = self.episode.description.encode_utf16().count();
            let b = f.at(0.0, f.width(), 15.0);
            let colour = if n > DESCRIPTION_MAX {
                DANGER
            } else {
                TEXT_FAINT
            };
            let said = format!("{n} of {DESCRIPTION_MAX}");
            f.text_right(b, &said, FONT_SIZE_SMALL, colour, Face::Plain);
            f.y += 21.0;
            let mut x = 0.0;
            for (name, value, act) in [
                ("Season", &self.season, "words:season"),
                ("Episode", &self.number, "words:number"),
            ] {
                let wide = crate::form::measure(name, FONT_SIZE, false) + 6.0;
                let b = f.at(x, wide, 24.0);
                f.text(b, name, FONT_SIZE, TEXT_DIM, Face::Plain);
                let b = f.at(x + wide, 44.0, 24.0);
                f.field(b, value, on(act));
                x += wide + 60.0;
            }
            let b = f.at(x, 36.0, 24.0);
            f.text(b, "Type", FONT_SIZE, TEXT_DIM, Face::Plain);
            let shown = TYPES.iter().find(|t| t.0 == self.episode.kind);
            let b = f.at(x + 34.0, 108.0, 24.0);
            f.pick(b, shown.map_or("", |t| t.1), free, "list:type");
            let b = f.at(x + 158.0, 90.0, 24.0);
            f.tick(b, self.episode.explicit, "Explicit", on("explicit"));
            f.y += 32.0;
            for p in self.problems() {
                f.para(&p, DANGER);
            }
        });
        f.section("SAVE TO", |f| {
            let mut b = f.row("Folder", 72.0);
            let right = b.max.x;
            b.max.x -= 86.0;
            f.search(b, &self.folder, "Choose a folder", on("words:folder"));
            b.min.x = b.max.x + 6.0;
            b.max.x = right;
            f.button(b, "Browse\u{2026}", free, "browse");
            if !self.folder.trim().is_empty() {
                let words = "Everything goes into ";
                let x = crate::form::measure(words, FONT_SIZE, false);
                let b = f.at(0.0, x, 18.0);
                f.text(b, words, FONT_SIZE, TEXT_DIM, Face::Plain);
                let b = f.at(x + 2.0, f.width() - x - 2.0, 18.0);
                let place = self.place().display().to_string();
                f.text(b, &place, FONT_SIZE, VALUE, Face::Strong);
                f.y += 28.0;
            }
        });
        f.section("AUDIO", |f| {
            fields::body(&self.format, SAME, Parts::All, free, f);
            let b = f.at(0.0, f.width(), 18.0);
            let words = of::describe_format(&self.format, self.src);
            f.text(b, &words, FONT_SIZE, VALUE, Face::Strong);
            f.y += 28.0;
            let b = f.row("Loudness", 72.0);
            let shown = match self.goal() {
                Some(t) => format!("Bring to {}", t.name),
                None => "Leave as mixed".into(),
            };
            f.pick(b, &shown, free, "list:target");
            if self.scan != "never" {
                scan_rows(
                    self.report.as_ref(),
                    self.goal(),
                    self.mono(),
                    &self.scan,
                    free,
                    0.0,
                    f,
                );
            }
            let mut said = match self.chapters {
                0 => "No chapter markers.".to_string(),
                1 => "1 chapter goes inside the file and into chapters.json.".into(),
                n => format!("{n} chapters go inside the file and into chapters.json."),
            };
            match self.ads {
                0 => {}
                1 => said.push_str(" 1 ad position is listed in episode.json."),
                n => said.push_str(&format!(" {n} ad positions are listed in episode.json.")),
            }
            said.push_str(" The finished file is read back and checked.");
            f.para(&said, TEXT_DIM);
        });
        if let Some(why) = &self.failed {
            f.para(why, DANGER);
        }
        if let Some(share) = share {
            working(f, share, self.doing);
        }
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        if self.replace {
            return vec![foot("Cancel", "keep"), foot("Replace", "replace").main()];
        }
        vec![
            foot("Cancel", "close"),
            foot("Make Package", "write").main().when(self.ready()),
        ]
    }

    pub(crate) fn list(&self, which: &str) -> Vec<(String, String)> {
        let row = |(i, n): (usize, String)| (n, format!("{which}:{i}"));
        let names: Vec<String> = match which {
            "type" => TYPES.iter().map(|t| t.1.to_string()).collect(),
            "target" => std::iter::once("Leave as mixed".to_string())
                .chain(self.targets.iter().map(|t| format!("Bring to {}", t.name)))
                .collect(),
            _ => fields::rows(&self.format, SAME, which),
        };
        names.into_iter().enumerate().map(row).collect()
    }

    pub(crate) fn typed(&mut self, what: &str, text: &str) {
        // An empty box means "not given"; anything else is read as a number.
        let number = |t: &str| {
            let t = t.trim();
            (!t.is_empty()).then(|| t.parse::<f64>().unwrap_or(f64::NAN))
        };
        match what {
            "words:title" => self.episode.title = text.trim().to_string(),
            "area:description" => self.episode.description = text.to_string(),
            "words:season" => {
                self.season = text.trim().to_string();
                self.episode.season = number(text);
            }
            "words:number" => {
                self.number = text.trim().to_string();
                self.episode.episode = number(text);
            }
            _ => self.folder = text.trim().to_string(),
        }
        self.failed = None;
    }
}

impl View {
    pub(crate) fn publish_command(&mut self, path: &str) -> bool {
        if path != PATH {
            return false;
        }
        if self.scene != Scene::Multitrack {
            self.chosen = Some("Open a session in the Multitrack editor first".into());
            return true;
        }
        let s = match self.session_now() {
            Ok(s) => s,
            Err(why) => {
                self.went_wrong(&why);
                return true;
            }
        };
        if crate::export::mixdown::session_end(&s) == 0 {
            self.chosen = Some("The session has no clips yet.".into());
            return true;
        }
        let kept = self.saved_value(KEPT);
        let mut format = of::sanitize_format(&kept["format"]);
        // Hosts want MP3; a kept choice of another kind is not carried over.
        if format.kind != Format::Mp3 {
            format = OutputFormat {
                kind: Format::Mp3,
                mp3_bitrate: 128,
                ..DEFAULT_FORMAT
            };
        }
        let own = self
            .session_source
            .as_ref()
            .and_then(|s| Some(s.0.parent()?.display().to_string()));
        let near = self.last_dir.as_ref().map(|d| d.display().to_string());
        let folder = kept["folder"].as_str().filter(|f| !f.is_empty());
        let count =
            |k: crate::session::model::MarkerKind| s.markers.iter().filter(|m| m.kind == k).count();
        let mono = s.master.channels == crate::session::model::ChannelLayout::Mono;
        let scan = self.saved_value("app.settings");
        let made = Publish {
            episode: EpisodeInfo {
                title: self.name.clone(),
                description: String::new(),
                season: None,
                episode: None,
                kind: EpisodeType::Full,
                explicit: false,
            },
            season: String::new(),
            number: String::new(),
            folder: folder
                .map(str::to_string)
                .or(own)
                .or(near)
                .unwrap_or_default(),
            format,
            normalize: kept["normalize"]
                .as_str()
                .unwrap_or("podcast-stereo")
                .to_string(),
            targets: self.loudness_targets(),
            chapters: count(crate::session::model::MarkerKind::Chapter),
            ads: count(crate::session::model::MarkerKind::AdSlot),
            src: Src {
                sample_rate: f64::from(s.sample_rate),
                channels: if mono { 1.0 } else { 2.0 },
                bit_depth: f64::from(s.bit_depth),
            },
            scan: scan["exportScan"].as_str().unwrap_or("ask").to_string(),
            report: None,
            replace: false,
            failed: None,
            doing: "Making the package",
        };
        self.close_modal();
        self.dialog = None;
        let quick = made.scan == "quick";
        let auto = quick || made.scan == "always";
        self.modal = Some(Modal::of(Kind::Publish(Box::new(made))));
        if auto {
            self.scan_package(quick);
        }
        true
    }

    pub fn publish_box(&mut self) -> Option<&mut Publish> {
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(Kind::Publish(p)) => Some(p),
            _ => None,
        }
    }

    pub(crate) fn publish_act(&mut self, what: &str, rest: &str) {
        match what {
            "browse" => return self.want_export_folder = true,
            "scan" => {
                let quick = self.publish_box().is_some_and(|p| p.scan == "quick");
                return self.scan_package(quick);
            }
            "write" => return self.make_package(false),
            "replace" => return self.make_package(true),
            _ => {}
        }
        let n = rest.parse::<usize>().unwrap_or(0);
        let Some(p) = self.publish_box() else { return };
        p.failed = None;
        match what {
            "keep" => p.replace = false,
            "explicit" => p.episode.explicit = !p.episode.explicit,
            "type" => p.episode.kind = TYPES.get(n).map_or(EpisodeType::Full, |t| t.0),
            "target" => {
                let t = n.checked_sub(1).and_then(|i| p.targets.get(i));
                p.normalize = t.map_or(String::new(), |t| t.id.clone());
            }
            "format" => {
                if let Some(x) = fields::FORMATS.get(n) {
                    p.format.kind = x.0;
                    let own = of::depths_for(x.0);
                    let fits = |d: &u32| own.iter().any(|o| o.0 == *d);
                    p.format.bit_depth = p.format.bit_depth.filter(fits);
                }
            }
            _ => {
                let was = p.format.channels;
                fields::picked(&mut p.format, what, n);
                if p.format.channels != was {
                    p.report = None;
                }
            }
        }
    }

    fn scan_package(&mut self, quick: bool) {
        let made = self
            .session_now()
            .map(|s| s.sample_rate)
            .and_then(|rate| self.session_on_disk(rate));
        let Some(p) = self.publish_box() else { return };
        let s = match made {
            Ok(s) => s,
            Err(why) => return p.failed = Some(why),
        };
        p.doing = "Scanning";
        self.modal_work(move |told| {
            let req = MixdownRequest {
                quick,
                ..Default::default()
            };
            let step = |d: u64, all: u64| told.share(d as f32 / all.max(1) as f32);
            let out = crate::export::loudness::measure(&s, &req, &told.stop, step);
            Box::new(move |v| {
                let Some(p) = v.publish_box() else { return };
                match out {
                    Ok(r) if !r.cancelled => p.report = Some(r),
                    Ok(_) => {}
                    Err(why) => p.failed = Some(why.to_string()),
                }
            })
        });
    }

    /// Makes the package. An episode that is there already is asked about first.
    fn make_package(&mut self, replace: bool) {
        let Some(p) = self.publish_box() else { return };
        if !p.ready() {
            return;
        }
        p.failed = None;
        p.replace = !replace && p.place().join(p.audio_name()).exists();
        if p.replace {
            return;
        }
        let own = p.clone();
        let kept = json!({
            "format": of::to_json(&own.format), "folder": own.folder.trim(),
            "normalize": own.normalize,
        });
        self.save_value(KEPT, kept);
        self.capture_plugins();
        let made = self
            .session_now()
            .map(|s| s.sample_rate)
            .and_then(|rate| self.session_on_disk(rate))
            .and_then(|s| Ok((s, encoder_format(&own.format)?)));
        let realtime = self.saved_value("app.settings")["realtimePlugins"] == true;
        let Some(p) = self.publish_box() else { return };
        let (session, format) = match made {
            Ok(m) => m,
            Err(why) => return p.failed = Some(why),
        };
        p.doing = "Making the package";
        let request = PublishRequest {
            folder: own.place(),
            job: MixJob {
                req: MixdownRequest {
                    format: Some(format),
                    realtime: realtime && crate::export_run::has_plugins(&session),
                    normalize: own.goal().map(|t| Normalize {
                        lufs: t.lufs,
                        peak: t.peak,
                    }),
                    ..Default::default()
                },
                path: own.place().join(own.audio_name()),
                session,
                chapters: true,
                markers: false,
                verify: true,
            },
            episode: own.episode,
        };
        let audio = request.job.path.clone();
        self.modal_work(move |told| {
            let out = crate::package::make(&request, told);
            Box::new(move |v| match out {
                Ok(Some(said)) => {
                    v.close_modal();
                    v.say_center(said, Some(&audio));
                }
                Ok(None) => v.chosen = Some("Cancelled. No package was made.".into()),
                Err(why) => match v.publish_box() {
                    Some(p) => p.failed = Some(why),
                    None => v.went_wrong(&why),
                },
            })
        });
    }
}
