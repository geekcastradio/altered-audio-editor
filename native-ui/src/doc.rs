// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Edits made by the app's own session operations (`session/ops.rs`), the ones the web interface
//! sends. What the window shows is put into the app's session type, the operations run on it, and
//! the window shows the result, as one undo step. Everything the session holds goes along, shown
//! here or not, so a feature's rules need writing only once.

#[cfg(all(feature = "media", not(test)))]
pub type Base = Option<std::sync::Arc<crate::session::model::Session>>;
#[cfg(not(all(feature = "media", not(test))))]
pub type Base = Option<std::sync::Arc<()>>;

#[cfg(all(feature = "media", not(test)))]
mod real {
    use crate::audio::MediaSrc;
    use crate::edits::{Edit, Snapshot};
    use crate::session::model::{new_id, MediaRef, Session};
    use crate::shell::View;
    use serde_json::Value;
    use std::sync::Arc;

    /// The rules shared with the web page count in the page's numbers, where 1 and 1.0 are the
    /// same; the operations want whole numbers written whole.
    fn whole(v: Value) -> Value {
        match v {
            Value::Number(n) => match n.as_f64() {
                Some(f) if n.is_f64() && f.fract() == 0.0 && f.abs() < 9e15 => (f as i64).into(),
                _ => Value::Number(n),
            },
            Value::Array(a) => a.into_iter().map(whole).collect(),
            Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, whole(v))).collect()),
            v => v,
        }
    }

    impl View {
        /// The session as the window shows it. Audio the window added is named, not written: its
        /// entry says what it is, and saving or playing puts a file behind it.
        pub fn session_now(&self) -> Result<Session, String> {
            let base = match (&self.master.base, &self.session_source) {
                (Some(b), _) => (**b).clone(),
                (None, Some((path, _))) => {
                    crate::session::file::open(path)
                        .map_err(|e| e.to_string())?
                        .session
                }
                (None, None) => Session::new(&self.name, self.rate_now()),
            };
            let used = crate::session_save::MediaUse {
                added: &self.media_src,
                rate: self.rate_now(),
            };
            crate::session_save::build(&base, &self.tracks, &self.master, &used, &mut |idx, src| {
                let wave = self.media.get(idx).and_then(|m| m.as_ref());
                let (path, name) = match src {
                    MediaSrc::File(p) => (p.clone(), String::new()),
                    MediaSrc::Audio(_, n) => (Default::default(), n.clone()),
                };
                let wave = wave.ok_or("audio of a clip is not loaded yet")?;
                Ok(MediaRef {
                    id: new_id(),
                    path: if name.is_empty() { path } else { name.into() },
                    relative_path: None,
                    sample_rate: wave.rate,
                    channels: wave.channels as u16,
                    length: wave.length,
                    stream: None,
                })
            })
        }

        /// The id the session gives the clip shown at (`track`, `clip`).
        pub fn clip_id(s: &Session, at: (usize, usize)) -> Option<String> {
            Some(s.tracks.get(at.0)?.clips.get(at.1)?.id.to_string())
        }

        /// Runs the operations `make` gives for the session, as one undo step called `label`.
        /// False when there were none to run.
        pub fn run_ops(
            &mut self,
            label: &'static str,
            make: impl FnOnce(&Session, &Value) -> Result<Vec<Value>, String>,
        ) -> Result<bool, String> {
            let mut s = self.session_now()?;
            let doc = serde_json::to_value(&s).map_err(|e| e.to_string())?;
            let ops = make(&s, &doc)?;
            if ops.is_empty() {
                return Ok(false);
            }
            // The window's media numbers by the ids the session now has.
            let ids = self.media_numbers(&s);
            for op in ops {
                Self::apply_op(&mut s, op).map_err(|e| format!("{label}: {e}"))?;
            }
            self.take_session(label, s, ids)?;
            Ok(true)
        }

        /// Does one operation to `s`.
        pub(crate) fn apply_op(s: &mut Session, op: Value) -> Result<(), String> {
            let op: crate::session::ops::Op =
                serde_json::from_value(whole(op)).map_err(|e| e.to_string())?;
            crate::session::ops::apply(s, &op)
                .map(|_| ())
                .map_err(|e| e.to_string())
        }

        /// Makes `s`, which came from `session_now` with its media numbers `ids`, what the window
        /// shows, as one undo step.
        pub(crate) fn take_session(
            &mut self,
            label: &'static str,
            s: Session,
            ids: Vec<(usize, String)>,
        ) -> Result<(), String> {
            let after = Self::shown_from(s, ids)?;
            let before = Snapshot {
                name: self.name.clone(),
                rate: self.session_rate,
                tracks: self.tracks.clone(),
                master: self.master.clone(),
            };
            self.edit(Edit::Session {
                before: Arc::new(before),
                after: Arc::new(after),
                label,
            });
            Ok(())
        }

        /// Keeps the ids `session_now` gave what was made in this window, so asking again gives
        /// the same ones. It changes nothing a person sees and is no undo step.
        pub(crate) fn keep_ids(
            &mut self,
            s: Session,
            ids: Vec<(usize, String)>,
        ) -> Result<(), String> {
            let now = Self::shown_from(s, ids)?;
            self.tracks = now.tracks;
            self.master = now.master;
            Ok(())
        }

        /// What the window shows of `s`, whose media has the window's numbers `ids`.
        fn shown_from(s: Session, ids: Vec<(usize, String)>) -> Result<Snapshot, String> {
            let text = serde_json::to_string(&s).map_err(|e| e.to_string())?;
            let mut l = crate::model::parse(&text)?;
            let number = |k: usize| {
                let id = s.media.get(k)?.id.to_string();
                ids.iter().find(|(_, i)| *i == id).map(|(n, _)| *n)
            };
            for c in l.tracks.iter_mut().flat_map(|t| t.clips.iter_mut()) {
                c.media = c.media.and_then(number);
            }
            let mut master = l.master;
            master.base = Some(Arc::new(s));
            master.media_ids = ids;
            Ok(Snapshot {
                name: l.name,
                rate: l.rate,
                tracks: l.tracks,
                master,
            })
        }

        /// The window's media numbers with the id each has in `s`, as `build` just gave them.
        pub(crate) fn media_numbers(&self, s: &Session) -> Vec<(usize, String)> {
            let mut out: Vec<(usize, String)> = self.master.media_ids.clone();
            if self.master.base.is_none() {
                let own = s.media.len() - self.media_src.len();
                out = (0..own).map(|i| (i, s.media[i].id.to_string())).collect();
            }
            // What the window added comes last in the session, in the same order.
            let first = s.media.len() - self.media_src.len();
            for (k, (idx, _)) in self.media_src.iter().enumerate() {
                let id = s.media[first + k].id.to_string();
                match out.iter_mut().find(|(n, _)| n == idx) {
                    Some(o) => o.1 = id,
                    None => out.push((*idx, id)),
                }
            }
            out
        }

        /// The same, saying in the window what went wrong or that nothing changed.
        pub fn run_ops_said(
            &mut self,
            label: &'static str,
            nothing: &str,
            make: impl FnOnce(&Session, &Value) -> Result<Vec<Value>, String>,
        ) -> bool {
            match self.run_ops(label, make) {
                Ok(true) => true,
                Ok(false) => {
                    self.chosen = Some(nothing.to_string());
                    false
                }
                Err(e) => {
                    self.went_wrong(&e);
                    false
                }
            }
        }
    }
}
