// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A plug-in of either kind. The rest of the host works with these and does not ask which it is.

use std::path::Path;
use std::sync::{Arc, Mutex};

use crate::com::Edit;
use crate::editor::{self, EditorWindow};
use crate::plugin::Tempo;
use crate::protocol::{ClassInfo, NoteEvent, ParamInfo};
use crate::{clap, module, plugin};

/// True for a `.clap` file. Everything else is read as VST3.
pub fn is_clap(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("clap"))
}

pub enum Plugin {
    Vst3(plugin::Plugin),
    Clap(clap::Plugin),
}

pub enum Audio {
    Vst3(plugin::Audio),
    Clap(clap::Audio),
}

/// The file plug-ins come from, open.
#[derive(Clone)]
pub enum Module {
    Vst3(Arc<module::Module>),
    Clap(Arc<clap::Module>),
}

impl Module {
    pub fn open(path: &Path) -> Result<Module, String> {
        Ok(if is_clap(path) {
            Module::Clap(Arc::new(clap::Module::open(path)?))
        } else {
            Module::Vst3(Arc::new(module::Module::open(path)?))
        })
    }

    /// What the file lists, by name. Controls and look-ahead are known once each one runs.
    pub fn classes(&self) -> Vec<ClassInfo> {
        let named = |subs: &str| {
            let s = subs.to_ascii_lowercase();
            s.contains("instrument") && !s.contains("fx")
        };
        let class = |cid, name, vendor, version, sub_categories: String| ClassInfo {
            cid,
            name,
            vendor,
            version,
            instrument: named(&sub_categories),
            keyed: None,
            sub_categories,
            params: Vec::new(),
            latency: 0,
            // Unknown until it runs. The window button says so if there is none.
            has_editor: true,
            note: None,
        };
        match self {
            Module::Vst3(m) => m
                .classes()
                .into_iter()
                .filter(|c| c.category == module::AUDIO_CLASS)
                .map(|c| {
                    let cid = module::cid_hex(&c.cid);
                    class(cid, c.name, c.vendor, c.version, c.sub_categories)
                })
                .collect(),
            Module::Clap(m) => m
                .list()
                .into_iter()
                .map(|l| {
                    let subs = l.categories();
                    class(l.id, l.name, l.vendor, l.version, subs)
                })
                .collect(),
        }
    }

    pub fn load(
        &self,
        cid: &str,
        rate: f64,
        state: Option<&str>,
    ) -> Result<(Plugin, Audio), String> {
        match self {
            Module::Vst3(m) => plugin::Plugin::load_from(m.clone(), cid, rate, state)
                .map(|(p, a)| (Plugin::Vst3(p), Audio::Vst3(a))),
            Module::Clap(m) => clap::Plugin::load_from(m.clone(), cid, rate, state)
                .map(|(p, a)| (Plugin::Clap(p), Audio::Clap(a))),
        }
    }
}

macro_rules! either {
    ($on:expr, $p:ident => $what:expr) => {
        match $on {
            Self::Vst3($p) => $what,
            Self::Clap($p) => $what,
        }
    };
}

impl Plugin {
    pub fn edits(&self) -> &Arc<Mutex<Vec<Edit>>> {
        either!(self, p => &p.edits)
    }

    pub fn latency(&self) -> u32 {
        either!(self, p => p.latency)
    }

    pub fn latency_now(&self) -> u32 {
        either!(self, p => p.latency_now())
    }

    pub fn params(&self) -> &[ParamInfo] {
        either!(self, p => &p.params)
    }

    pub fn instrument(&self) -> bool {
        either!(self, p => p.instrument)
    }

    /// It has a second input, a key it can listen to.
    pub fn keyed(&self) -> bool {
        either!(self, p => p.keyed)
    }

    pub fn state(&self) -> String {
        either!(self, p => p.state())
    }

    pub fn has_editor(&self) -> bool {
        match self {
            Plugin::Vst3(p) => p.controller.is_some(),
            Plugin::Clap(p) => p.has_window(),
        }
    }

    /// Shows a value on the plug-in's controls. A CLAP plug-in does that by itself when the value
    /// reaches its audio side.
    pub fn set_param(&self, id: u32, value: f64) {
        if let Plugin::Vst3(p) = self {
            p.set_param(id, value);
        }
    }

    /// Work the plug-in asked the main thread for.
    pub fn tick(&self) {
        if let Plugin::Clap(p) = self {
            p.tick();
        }
    }

    pub fn open_window(&self, title: &str, owner: u64) -> Result<Box<dyn EditorWindow>, String> {
        match self {
            Plugin::Vst3(p) => match p.controller.as_ref() {
                Some(c) => editor::open(c, title, p.edits.clone(), owner),
                None => Err("This plug-in has no window of its own.".into()),
            },
            Plugin::Clap(p) => editor::open_clap(p, title, owner),
        }
    }
}

impl Audio {
    pub fn process(
        &mut self,
        position: i64,
        changes: &[(u32, f64)],
        notes: &[NoteEvent],
        io: &mut [f32],
        key: &[f32],
    ) {
        either!(self, a => a.process(position, changes, notes, io, key));
    }

    pub fn flush(&mut self, changes: &[(u32, f64)]) {
        either!(self, a => a.flush(changes));
    }

    pub fn set_tempo(&mut self, tempo: Tempo) {
        either!(self, a => a.set_tempo(tempo));
    }

    pub fn reset(&mut self) {
        either!(self, a => a.reset());
    }

    /// Control changes from the plug-in's window, for the next block.
    pub fn from_editor(&self) -> Arc<Mutex<Vec<(u32, f64)>>> {
        either!(self, a => a.from_editor.clone())
    }
}
