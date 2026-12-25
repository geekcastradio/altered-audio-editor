// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Clip > Edit Clip Part in Waveform Editor, Multitrack > Insert Session as Clip, and Save for a
//! file this window made. Copying a part, mixing and writing are the app's own code, on a thread.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

use crate::audio::{Audio, LiveSource, MediaSrc, Sink};
use crate::shell::{Scene, View};
use crate::waveform::WaveData;

/// The folder beside the session that holds the parts.
const PARTS: &str = "Clip Parts";
/// Sound kept on each side of a part, so its edges can still be moved.
const MARGIN_SECONDS: f64 = 1.0;

pub(crate) type Done = Box<dyn FnOnce(&mut View) + Send>;

/// Work off the window's thread, and what to do with it.
#[derive(Default)]
pub struct Work(Option<Receiver<Done>>);

fn in_parts(path: &Path) -> bool {
    path.parent()
        .and_then(Path::file_name)
        .is_some_and(|n| n == PARTS)
}

/// Whether Save can write this kind of file.
fn writable(path: &Path) -> bool {
    path.extension().is_some_and(|e| {
        ["wav", "flac", "mp3"]
            .iter()
            .any(|k| e.eq_ignore_ascii_case(k))
    })
}

/// `name` in `folder`, numbered when that is taken.
fn free_name(folder: &Path, name: &str) -> PathBuf {
    let plain: String = name
        .chars()
        .map(|c| if r#"\/:*?"<>|"#.contains(c) { '_' } else { c })
        .collect();
    let mut path = folder.join(format!("{plain}.wav"));
    let mut n = 1;
    while path.exists() {
        n += 1;
        path = folder.join(format!("{plain} {n}.wav"));
    }
    path
}

/// A file's drawing, and its sound at `rate`.
fn load(path: &Path, rate: u32) -> Result<(WaveData, Audio), String> {
    Ok((
        crate::media::wave_data(path)?,
        crate::sound::decode(path, rate)?,
    ))
}

/// Interleaved stereo at `from` Hz as `to` Hz, by the app's own converter.
pub(crate) fn at_rate(samples: Vec<f32>, from: u32, to: u32) -> Result<Vec<f32>, String> {
    if from == to {
        return Ok(samples);
    }
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("aae-rate-{}-{n}.wav", std::process::id()));
    let made = crate::session_save::write_wav(&Audio::from(samples), from, &path)
        .and_then(|()| crate::sound::decode(&path, to));
    let _ = std::fs::remove_file(&path);
    let audio = made?;
    let mut out = vec![0.0; audio.frames() as usize * 2];
    audio.read(0, &mut out);
    Ok(out)
}

/// Mixes the saved session at `path` for a clip: its name, drawing and sound, and the notice.
fn mix_session(path: &Path, rate: u32) -> Result<(WaveData, Audio, String), String> {
    let s = crate::session::file::open(path)
        .map_err(|e| e.to_string())?
        .session;
    let missing = s.media.iter().filter(|m| !m.path.is_file()).count();
    let mix = crate::session_mix::SessionMix::new(s, rate);
    let total = mix.frames();
    if total == 0 {
        return Err("That session has no sound to insert.".into());
    }
    let mut sink = Sink::new(rate);
    let mut peak = 0.0f32;
    let mut block = vec![0.0f32; rate as usize * 2];
    let mut at = 0;
    while at < total {
        let n = u64::from(rate).min(total - at) as usize;
        mix.read(at, &mut block[..n * 2]);
        peak = block[..n * 2].iter().fold(peak, |p, v| p.max(v.abs()));
        sink.push(&block[..n * 2]).map_err(|e| e.to_string())?;
        at += n as u64;
    }
    let audio = sink.finish().map_err(|e| e.to_string())?;
    let name = crate::session_rules::mix_name(&path.to_string_lossy());
    let wave = crate::waveedit::wave_data_audio(&name, &audio, rate, 2);
    let notice = crate::session_rules::insert_notice(&name, missing as f64, f64::from(peak));
    Ok((wave, audio, notice))
}

/// Writes `audio` over the file at `path`, in the kind, rate, channels and depth it has. A failed
/// write leaves the old file as it was.
fn write_over(
    path: &Path,
    audio: Audio,
    rate: u32,
    mut cues: Vec<crate::waveedit::Mark>,
) -> Result<(), String> {
    let was = crate::codecs::probe(path).map_err(|e| e.to_string())?;
    // Marks count in the file's own samples.
    let own = |v: u64| (v as f64 * f64::from(was.sample_rate) / f64::from(rate)).round() as u64;
    for c in &mut cues {
        (c.0, c.1) = (own(c.0), own(c.1));
    }
    let ext = path.extension().unwrap_or_default().to_string_lossy();
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let tmp = path.with_file_name(format!(".{stem}.saving.{ext}"));
    let req = crate::shell::ExportRequest {
        path: tmp.clone(),
        what: crate::shell::ExportWhat::Audio(audio),
        rate,
        cues,
    };
    crate::media::write_like(&req, was.sample_rate, was.channels)
        .and_then(|_| {
            std::fs::rename(&tmp, path)
                .map_err(|e| format!("Could not replace {}: {e}", path.display()))
        })
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        })
}

impl View {
    /// Runs one of these. False when `path` is none of them, or Save has to ask for a place.
    pub(crate) fn part_command(&mut self, path: &str) -> bool {
        match path {
            "Clip > Edit Clip Part in Waveform Editor" if self.scene == Scene::Multitrack => {
                if let Err(e) = self.edit_clip_part() {
                    self.chosen = Some(e);
                }
            }
            "Multitrack > Insert Session as Clip..." if self.scene == Scene::Multitrack => {
                self.want_insert_session = true;
            }
            "File > Save Audio" => return self.save_own_file(),
            _ => return false,
        }
        true
    }

    pub(crate) fn work(
        &mut self,
        said: &str,
        make: impl FnOnce() -> Result<Done, String> + Send + 'static,
    ) {
        if self.part_work.0.is_some() {
            self.chosen = Some("Wait for the current job to finish.".into());
            return;
        }
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let done = make().unwrap_or_else(|e| Box::new(move |v: &mut View| v.went_wrong(&e)));
            let _ = tx.send(done);
        });
        self.part_work.0 = Some(rx);
        self.chosen = Some(said.into());
    }

    /// Once a frame: takes in finished work. True while some is going on.
    pub fn poll_part_work(&mut self) -> bool {
        let Some(rx) = &self.part_work.0 else {
            return false;
        };
        match rx.try_recv() {
            Err(TryRecvError::Empty) => return true,
            Ok(done) => {
                self.part_work.0 = None;
                done(self);
            }
            Err(TryRecvError::Disconnected) => {
                self.part_work.0 = None;
                self.went_wrong("That could not be finished.");
            }
        }
        false
    }

    /// The session at `path` mixed down, as one clip at the playhead on the selected track.
    pub fn insert_session(&mut self, path: &Path) {
        let same = |p: &PathBuf| p == path;
        if self.save_to.as_ref().is_some_and(same)
            || self.session_source.as_ref().is_some_and(|s| same(&s.0))
        {
            self.chosen = Some("That is the session you are editing. Pick a different one.".into());
            return;
        }
        let (path, rate) = (path.to_path_buf(), self.rate_now());
        self.work("Mixing the session down\u{2026}", move || {
            let (wave, audio, notice) = mix_session(&path, rate)?;
            Ok(Box::new(move |v: &mut View| {
                if v.scene != Scene::Multitrack {
                    v.chosen = Some("The session was left before the clip was ready.".into());
                    return;
                }
                v.pending_src = Some(MediaSrc::Audio(audio.clone(), wave.name.clone()));
                v.insert_audio(v.tracks.is_empty(), wave, Some((audio, rate)));
                v.chosen = Some(notice);
            }))
        });
    }

    /// The folder of the saved session. None until it is saved.
    pub(crate) fn session_folder(&self) -> Option<PathBuf> {
        let place = self
            .save_to
            .clone()
            .or_else(|| self.session_source.as_ref().map(|s| s.0.clone()))
            .filter(|_| !(self.unsaved_new && self.save_to.is_none()))?;
        place.parent().map(Path::to_path_buf)
    }

    fn edit_clip_part(&mut self) -> Result<(), String> {
        let [at] = self.chosen_clips()[..] else {
            return Err("Select one clip.".into());
        };
        let c = self.tracks[at.0].clips[at.1].clone();
        if c.locked || c.more.reversed {
            self.open_clip_at(at)?;
            self.chosen = Some(format!(
                "{}, so its whole file was opened. Unlock it{} to edit just its part.",
                if c.locked {
                    "The clip is locked"
                } else {
                    "The clip plays backwards"
                },
                if c.more.reversed {
                    " and play it forwards"
                } else {
                    ""
                }
            ));
            return Ok(());
        }
        let rate = self.session_now()?.sample_rate;
        let s = self.session_on_disk(rate)?;
        let clip = s
            .tracks
            .get(at.0)
            .and_then(|t| t.clips.get(at.1))
            .ok_or("The clip is not there")?;
        let media = s
            .media_by_id(clip.media_id)
            .filter(|m| m.path.is_file())
            .cloned()
            .ok_or_else(|| format!("The file for \"{}\" is missing from this session.", c.name))?;
        let own_rate = f64::from(if media.sample_rate > 0 {
            media.sample_rate
        } else {
            rate
        });
        // Already its own part and no other clip plays it: edit that file as it is.
        let shared = s
            .tracks
            .iter()
            .flat_map(|t| &t.clips)
            .any(|o| o.id != clip.id && o.media_id == media.id);
        let (sin, sout) = (clip.source_in, clip.source_out);
        if in_parts(&media.path) && !shared {
            self.show_part(&media.path, sin, sout);
            return Ok(());
        }
        let beside = self
            .session_folder()
            .ok_or("Save the session first. Clip parts are kept in a folder next to it.")?;
        let margin = (MARGIN_SECONDS * own_rate).round() as u64;
        let from = sin.saturating_sub(margin);
        let end = if media.length > 0 {
            media.length
        } else {
            sout + margin
        };
        let to = end.min(sout + margin);
        let (play_rate, name) = (self.rate_now(), format!("{} Part", c.name));
        self.work("Copying the clip's part\u{2026}", move || {
            let folder = beside.join(PARTS);
            std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
            let path = free_name(&folder, &name);
            crate::export::region::copy_region_stream(&media.path, media.stream, from, to, &path)
                .map_err(|e| e.to_string())?;
            let (wave, audio) = load(&path, play_rate)?;
            Ok(Box::new(move |v: &mut View| {
                let same = v
                    .tracks
                    .get(at.0)
                    .and_then(|t| t.clips.get(at.1))
                    .is_some_and(|now| *now == c);
                if !same {
                    v.went_wrong(
                        "The clip changed while its part was copied. Nothing was changed.",
                    );
                    return;
                }
                let wave = Arc::new(wave);
                v.media.push(Some(wave.clone()));
                let number = v.media.len() - 1;
                v.set_pcm(&wave, audio.clone());
                v.media_src.push((number, MediaSrc::File(path.clone())));
                let mut tracks = v.tracks.clone();
                let clip = &mut tracks[at.0].clips[at.1];
                let moved = (from as f64 / own_rate) as f32;
                clip.media = Some(number);
                clip.offset -= moved;
                if let Some(l) = &mut clip.looped {
                    l.0 -= moved;
                }
                v.replace_tracks("Edit Clip Part", tracks);
                v.choose_clips(&[at]);
                v.add_file((*wave).clone());
                if let Some(f) = v.selected_file.and_then(|i| v.files.get_mut(i)) {
                    f.path = Some(path.clone());
                }
                let open = v.wave.clone();
                v.open_audio(&open, audio, play_rate);
                v.show_part(&path, sin - from, sout - from);
            }))
        });
        Ok(())
    }

    /// Opens a part in the Waveform editor with the clip's own stretch selected and filling it.
    fn show_part(&mut self, path: &Path, a: u64, b: u64) {
        let Some(i) = self
            .files
            .iter()
            .position(|f| f.path.as_deref() == Some(path))
        else {
            // Listed once it is read; the whole file shows then.
            self.want_converted = Some(path.to_path_buf());
            return;
        };
        self.selected_file = Some(i);
        self.open_file(i);
        self.selection = Some((a as f64, b as f64));
        self.playhead = (a as f64 / f64::from(self.wave.rate.max(1))) as f32;
        self.zoom_to_selection(self.size.0, self.size.1);
        self.chosen =
            Some("Edit the clip's part here. Save puts the change in the session.".into());
    }

    /// File > Save in the Waveform editor. A file this window made (a clip's part, or a copy from
    /// Save Audio As) is written over; any other is never touched, so Save asks for a place.
    fn save_own_file(&mut self) -> bool {
        let Some(i) = self.selected_file.filter(|_| self.scene == Scene::Waveform) else {
            return false;
        };
        let Some((path, own)) = self
            .files
            .get(i)
            .and_then(|f| Some((f.path.clone()?, f.own)))
        else {
            return false;
        };
        if !(own || in_parts(&path)) || !writable(&path) || !path.is_file() {
            return false;
        }
        let Some(doc) = &self.wave_doc else {
            return false;
        };
        let (samples, rate) = (doc.render_all(), doc.rate);
        let cues = doc.cues();
        let shown = self.wave.clone();
        self.work("Saving\u{2026}", move || {
            let audio = Audio::from(samples);
            write_over(&path, audio.clone(), rate, cues)?;
            let wave = crate::media::wave_data(&path)?;
            Ok(Box::new(move |v: &mut View| {
                v.part_saved(&path, &shown, wave, audio);
            }))
        });
        true
    }

    /// A file was written over: the clips that play it play the new sound.
    fn part_saved(&mut self, path: &Path, shown: &Arc<WaveData>, wave: WaveData, audio: Audio) {
        let wave = Arc::new(wave);
        let added = self.media_src.iter().filter_map(|(n, s)| match s {
            MediaSrc::File(p) if p == path => Some(*n),
            _ => None,
        });
        let mut playing: Vec<usize> = added.collect();
        if let Ok(s) = self.session_now() {
            playing.extend((0..s.media.len()).filter(|i| s.media[*i].path == path));
        }
        let mut any = false;
        for n in playing {
            if let Some(m) = self.media.get_mut(n).filter(|m| m.is_some()) {
                *m = Some(wave.clone());
                any = true;
            }
        }
        if any {
            self.set_pcm(&wave, audio);
            // The engine reads the file again: its length may have changed.
            if let Ok(mut f) = self.play_files.lock() {
                f.forget(path);
            }
        }
        if let Some(i) = self
            .files
            .iter()
            .position(|f| f.path.as_deref() == Some(path) && Arc::ptr_eq(&f.wave, shown))
        {
            if let Some(h) = self.file_history_mut(i) {
                h.mark_saved();
            }
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        self.chosen = Some(format!("Saved {name}"));
        if let Some(after) = self.leaving.take() {
            self.leave_next(after);
        }
    }
}
