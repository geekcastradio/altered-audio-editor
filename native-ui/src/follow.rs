// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Follow Playhead: the view goes along while it plays. A scroll by hand lets go of it, so another
//! part can be looked at; a zoom does not. The Multitrack editor picks it up again once the view has
//! been left alone with the playhead in it, and both when playing starts or the playhead is moved.

use crate::shell::{layout, Scene, View};

/// How long the Multitrack's view has to be left alone, in thousandths of a second.
const ALONE: i64 = 400;

#[derive(Clone, Debug, Default)]
pub struct Following {
    /// When the view was last moved by hand, while that holds the following.
    held: Option<i64>,
    /// The view as it was left: its left edge and its zoom.
    left: Option<(f64, f64)>,
    scene: Option<Scene>,
}

impl Following {
    /// Playing stopped, or the playhead was moved.
    pub(crate) fn fresh(&mut self) {
        self.held = None;
        self.left = None;
    }

    /// Notes the view as it is now. True while it is held.
    fn look(&mut self, scene: Scene, start: f64, zoom: f64, now: i64) -> bool {
        if self.scene != Some(scene) {
            self.fresh();
            self.scene = Some(scene);
        }
        if let Some((was, at)) = self.left {
            if zoom == at && start != was {
                self.held = Some(now);
            }
        }
        self.left = Some((start, zoom));
        self.held.is_some()
    }
}

impl View {
    /// The open file's bit depth as it is shown, and whether it was never saved.
    pub fn about_open_file(&self) -> (String, bool) {
        let a = self.about_file();
        (a.depth, a.unsaved)
    }

    /// What the line over the Waveform editor's ruler says of the file.
    pub(crate) fn about_file(&self) -> crate::waveform::About<'_> {
        let same = |f: &&crate::shell::FileRow| std::sync::Arc::ptr_eq(&f.wave, &self.wave);
        let path = self.files.iter().find(same).and_then(|f| f.path.as_ref());
        let depth = match path {
            Some(path) => self.depth(path),
            // Audio of the window's own is held as 32-bit numbers.
            None => "32-bit".into(),
        };
        let rate = f64::from(self.wave.rate);
        let took = self.taking.as_ref().filter(|_| self.recording);
        let live = took.and_then(|t| {
            let wave = self.live_takes.get("wave")?.wave.as_ref()?;
            Some((f64::from(t.from) * rate, wave))
        });
        crate::waveform::About {
            samples: None,
            depth,
            unsaved: path.is_none(),
            smooth: self.choices.smooth,
            averages: self.averages(),
            chained: None,
            live: live.filter(|l| l.1.length > 0),
        }
    }

    /// "16-bit", or the format's name for a file that has no bit depth. Read once for a file.
    fn depth(&self, path: &std::path::Path) -> String {
        let mut kept = self.depth_of.borrow_mut();
        if let Some((_, said)) = kept.as_ref().filter(|k| k.0 == path) {
            return said.clone();
        }
        #[cfg(all(feature = "media", not(test)))]
        let said = crate::codecs::probe(path).map_or_else(
            |_| String::new(),
            |i| match i.bit_depth {
                Some(b) => format!("{b}-bit"),
                None => i.format.to_uppercase(),
            },
        );
        #[cfg(not(all(feature = "media", not(test))))]
        let said = String::new();
        *kept = Some((path.to_path_buf(), said.clone()));
        said
    }

    /// Moves the view with the playhead, when it should.
    pub fn follow_tick(&mut self, now: i64) {
        if !self.choices.follow || self.scrub.is_some() {
            return self.following.fresh();
        }
        let (w, h) = self.size;
        match self.scene {
            Scene::Multitrack => {
                let width = crate::multitrack::lane_width(layout(w, h).editor);
                let v = self.mt_view;
                let zoom = f64::from(v.pps);
                if self
                    .following
                    .look(self.scene, f64::from(v.start), zoom, now)
                {
                    let x = (self.playhead - v.start) * v.pps;
                    let alone = self.following.held.is_some_and(|t| now - t > ALONE);
                    if (0.0..=width).contains(&x) && alone {
                        self.following.held = None;
                    }
                    return;
                }
                self.mt_view = if self.choices.smooth {
                    v.gliding(self.playhead, width)
                } else {
                    v.paging(self.playhead, width)
                };
                self.following.left = Some((f64::from(self.mt_view.start), zoom));
            }
            Scene::Waveform => {
                let (_, width, _, _) = self.wave_box(w, h);
                let (scroll, spp) = self.wave_view().resolved(self.wave.length, width);
                if self.following.look(self.scene, scroll, spp, now) || spp <= 0.0 {
                    return;
                }
                let at = f64::from(self.playhead) * f64::from(self.wave.rate);
                // A selection that fills the view stays put while it plays.
                let x = |s: f64| (s - scroll) / spp;
                let wide = width as f64;
                if let Some((a, b)) = self.wave_view().selection {
                    if at >= a && at <= b && x(a) >= -1.0 && x(b) <= wide + 1.0 {
                        return;
                    }
                }
                let most = match self.recording {
                    // The take is not in the file yet: its end may go past the file's.
                    true => at,
                    false => (self.wave.length as f64 - wide * spp).max(0.0),
                };
                let to = if self.choices.smooth {
                    if x(at) >= 0.0 && x(at) < wide / 2.0 {
                        return;
                    }
                    (at - wide / 2.0 * spp).clamp(0.0, most)
                } else if x(at) > wide - 20.0 || x(at) < 0.0 {
                    (at - 20.0 * spp).clamp(0.0, most)
                } else {
                    return;
                };
                if to != scroll {
                    self.zoom = Some((to, spp));
                    self.following.left = Some((to, spp));
                }
            }
            _ => {}
        }
    }
}
