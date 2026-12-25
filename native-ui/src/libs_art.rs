// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The small waveforms and pictures in the Libraries panel. They are read one file at a time off
//! the window's thread, the first time one shows, and kept while the window is open.

use std::path::Path;

use egui::Rect;

use crate::shell::P;

#[cfg(all(feature = "media", not(test)))]
mod store {
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};
    use std::sync::mpsc::Sender;
    use std::sync::{Mutex, OnceLock};

    /// How many columns of a waveform are kept, and how many pixels across a picture is.
    const COLUMNS: usize = 200;
    const ACROSS: u32 = 256;
    /// Larger pictures are left alone, as when one is made a cover.
    const MOST: u64 = 8 * 1024 * 1024;

    pub enum Art {
        Waiting,
        Wave(Vec<(f32, f32)>),
        Picture(egui::ColorImage),
        Shown(egui::TextureHandle),
        Bad,
    }

    type Job = (PathBuf, egui::Context);

    pub struct Store {
        pub all: Mutex<HashMap<PathBuf, Art>>,
        ask: Mutex<Sender<Job>>,
    }

    static STORE: OnceLock<Store> = OnceLock::new();

    pub fn store() -> &'static Store {
        STORE.get_or_init(|| {
            let (tx, rx) = std::sync::mpsc::channel::<Job>();
            std::thread::spawn(move || {
                while let Ok((path, ctx)) = rx.recv() {
                    let art = read(&path).unwrap_or(Art::Bad);
                    if let Ok(mut all) = store().all.lock() {
                        all.insert(path, art);
                    }
                    ctx.request_repaint();
                }
            });
            Store {
                all: Mutex::default(),
                ask: Mutex::new(tx),
            }
        })
    }

    impl Store {
        /// Asks for a file that has not been read.
        pub fn want(&self, all: &mut HashMap<PathBuf, Art>, path: &Path, ctx: &egui::Context) {
            all.insert(path.to_path_buf(), Art::Waiting);
            if let Ok(ask) = self.ask.lock() {
                let _ = ask.send((path.to_path_buf(), ctx.clone()));
            }
        }
    }

    pub fn read(path: &Path) -> Option<Art> {
        if crate::library::store::is_image(path) {
            if std::fs::metadata(path).ok()?.len() > MOST {
                return None;
            }
            let picture = image::load_from_memory(&std::fs::read(path).ok()?).ok()?;
            let small = picture.thumbnail(ACROSS, ACROSS).to_rgba8();
            let size = [small.width() as usize, small.height() as usize];
            let image = egui::ColorImage::from_rgba_unmultiplied(size, small.as_raw());
            return Some(Art::Picture(image));
        }
        let wave = crate::media::wave_data(path).ok()?;
        let per = wave.length as f64 / COLUMNS as f64;
        (wave.length > 0 && wave.channels > 0)
            .then(|| Art::Wave(crate::waveform::columns(&wave, 0, 0.0, per, COLUMNS)))
    }
}

/// Draws the whole of an audio file small.
#[cfg(all(feature = "media", not(test)))]
pub(crate) fn wave(p: &P, b: Rect, path: &Path, colour: egui::Color32) {
    use store::{store, Art};
    let kept = store();
    let Ok(mut all) = kept.all.lock() else { return };
    match all.get(path) {
        None => kept.want(&mut all, path, p.p.ctx()),
        Some(Art::Wave(columns)) => {
            let (mid, half) = (b.center().y, b.height() / 2.0);
            let wide = b.width().max(1.0) as usize;
            for x in 0..wide {
                let from = x * columns.len() / wide;
                let to = ((x + 1) * columns.len() / wide).max(from + 1);
                let of = &columns[from..to.min(columns.len())];
                let lo = of.iter().map(|c| c.0).fold(0.0, f32::min);
                let hi = of.iter().map(|c| c.1).fold(0.0, f32::max);
                let (y0, y1) = (mid - hi * half, mid - lo * half);
                let x = b.min.x + x as f32;
                p.rect(crate::shell::r(x, y0, x + 1.0, y1.max(y0 + 1.0)), colour);
            }
        }
        // A file that cannot be read has a line through it.
        Some(Art::Bad) => p.hline(b.center().y, b.min.x, b.max.x, crate::theme::DANGER),
        _ => {}
    }
}

/// Draws a picture to fill a box, cut at its longer sides.
#[cfg(all(feature = "media", not(test)))]
pub(crate) fn picture(p: &P, b: Rect, path: &Path) {
    use store::{store, Art};
    p.rect(b, crate::theme::SURFACE_3);
    let kept = store();
    let Ok(mut all) = kept.all.lock() else { return };
    let shown = match all.get(path) {
        None => {
            kept.want(&mut all, path, p.p.ctx());
            return;
        }
        Some(Art::Picture(image)) => {
            let name = path.to_string_lossy();
            let made =
                p.p.ctx()
                    .load_texture(name, image.clone(), Default::default());
            all.insert(path.to_path_buf(), Art::Shown(made.clone()));
            made
        }
        Some(Art::Shown(t)) => t.clone(),
        _ => return,
    };
    let [w, h] = shown.resolution().map(|n| n.max(1) as f32);
    let (want, has) = (b.width() / b.height().max(1.0), w / h);
    let (u, v) = if has > want {
        ((1.0 - want / has) / 2.0, 0.0)
    } else {
        (0.0, (1.0 - has / want) / 2.0)
    };
    let part = crate::shell::r(u, v, 1.0 - u, 1.0 - v);
    p.p.image(shown.id(), b, part, egui::Color32::WHITE);
}

#[cfg(not(all(feature = "media", not(test))))]
pub(crate) fn wave(_: &P, _: Rect, _: &Path, _: egui::Color32) {}

#[cfg(not(all(feature = "media", not(test))))]
pub(crate) fn picture(p: &P, b: Rect, _: &Path) {
    p.rect(b, crate::theme::SURFACE_3);
}
