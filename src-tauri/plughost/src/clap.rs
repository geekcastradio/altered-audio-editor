// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! One running CLAP plug-in, split the same way as a VST3 one: [`Plugin`] (setup, settings,
//! window) on the host's main thread and [`Audio`] (the processing) on its audio thread.
//!
//! The editor speaks of every control as 0 to 1, as VST3 does, so values are turned into the
//! control's own range on the way in and back on the way out.

use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr, CString};
use std::path::Path;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::ThreadId;

use clap_sys::audio_buffer::clap_audio_buffer;
use clap_sys::entry::clap_plugin_entry;
use clap_sys::events::*;
use clap_sys::ext::audio_ports::{
    clap_audio_port_info, clap_plugin_audio_ports, CLAP_EXT_AUDIO_PORTS,
};
use clap_sys::ext::gui::{clap_host_gui, clap_plugin_gui, CLAP_EXT_GUI};
use clap_sys::ext::latency::{clap_host_latency, clap_plugin_latency, CLAP_EXT_LATENCY};
use clap_sys::ext::note_ports::{
    clap_note_port_info, clap_plugin_note_ports, CLAP_EXT_NOTE_PORTS, CLAP_NOTE_DIALECT_CLAP,
};
use clap_sys::ext::params::*;
use clap_sys::ext::state::{clap_host_state, clap_plugin_state, CLAP_EXT_STATE};
use clap_sys::ext::thread_check::{clap_host_thread_check, CLAP_EXT_THREAD_CHECK};
use clap_sys::factory::plugin_factory::{clap_plugin_factory, CLAP_PLUGIN_FACTORY_ID};
use clap_sys::fixedpoint::CLAP_BEATTIME_FACTOR;
use clap_sys::host::clap_host;
use clap_sys::plugin::{clap_plugin, clap_plugin_descriptor};
use clap_sys::process::{clap_process, CLAP_PROCESS_ERROR};
use clap_sys::stream::{clap_istream, clap_ostream};
use clap_sys::version::{clap_version_is_compatible, CLAP_VERSION};
use libloading::Library;

use crate::com::Edit;
use crate::plugin::Tempo;
use crate::protocol::{base64_decode, base64_encode, NoteEvent, ParamInfo, MAX_BLOCK};

/// The text at `p`, or nothing where a plug-in left it out.
///
/// # Safety
/// `p` is null or points at a C string that lives through the call.
unsafe fn text(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: not null, and a C string per this function's contract.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// Text in a fixed field, which may fill it to the end.
fn field(buf: &[c_char]) -> String {
    let bytes: Vec<u8> = buf
        .iter()
        .take_while(|c| **c != 0)
        .map(|c| *c as u8)
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// A `.clap` file, open.
pub struct Module {
    entry: *const clap_plugin_entry,
    factory: *const clap_plugin_factory,
    lib: Option<Library>,
}

// SAFETY: the entry and factory are tables that live as long as the library, which is never unloaded.
// Only the main thread calls them, and the last holder lets go there too.
unsafe impl Send for Module {}
// SAFETY: as above.
unsafe impl Sync for Module {}

/// One plug-in a file holds.
#[derive(Debug, Clone)]
pub struct Listed {
    pub id: String,
    pub name: String,
    pub vendor: String,
    pub version: String,
    pub features: Vec<String>,
}

impl Listed {
    pub fn instrument(&self) -> bool {
        self.features.iter().any(|f| f == "instrument")
    }

    /// The features the way VST3 writes its categories, for the menus: "Fx|Compressor".
    pub fn categories(&self) -> String {
        let kind = if self.instrument() {
            "Instrument"
        } else {
            "Fx"
        };
        let plain = ["instrument", "audio-effect", "stereo", "mono"];
        let more = self
            .features
            .iter()
            .filter(|f| !plain.contains(&f.as_str()));
        let title = |f: &String| {
            let mut c = f.chars();
            let first = c.next().map(|c| c.to_ascii_uppercase());
            first.into_iter().chain(c).collect::<String>()
        };
        std::iter::once(kind.to_string())
            .chain(more.map(title))
            .collect::<Vec<_>>()
            .join("|")
    }
}

impl Module {
    pub fn open(path: &Path) -> Result<Module, String> {
        // A Mac's `.clap` is a bundle, as its `.vst3` is; elsewhere it is the library itself.
        let file = crate::module::library_path(path)?;
        // SAFETY: loading a library runs its initializers, which Rust cannot check. That is why
        // this host is a process of its own: a plug-in that misbehaves takes down only that.
        let lib = unsafe { Library::new(file) }
            .map_err(|e| format!("Could not load the plug-in: {e}"))?;
        let place = CString::new(path.to_string_lossy().as_bytes())
            .map_err(|_| "The path has a character plug-ins cannot read.")?;
        // SAFETY: `clap_entry` is a static of the type the CLAP headers declare, valid while the
        // library is loaded, which Module keeps. Its functions are called on the main thread, init
        // first and once, and the strings handed over outlive the calls.
        unsafe {
            let entry: *const clap_plugin_entry = *lib
                .get::<*const clap_plugin_entry>(b"clap_entry\0")
                .map_err(|_| "This is not a CLAP plug-in (no clap_entry).")?;
            let e = entry.as_ref().ok_or("The plug-in has no entry.")?;
            if !clap_version_is_compatible(e.clap_version) {
                return Err("This plug-in was made for an early version of CLAP.".into());
            }
            if !e.init.is_some_and(|f| f(place.as_ptr())) {
                return Err("The plug-in refused to start.".into());
            }
            let factory = e
                .get_factory
                .map_or(ptr::null(), |f| f(CLAP_PLUGIN_FACTORY_ID.as_ptr()));
            if factory.is_null() {
                return Err("The file holds no plug-ins.".into());
            }
            Ok(Module {
                entry,
                factory: factory.cast(),
                lib: Some(lib),
            })
        }
    }

    pub fn list(&self) -> Vec<Listed> {
        // SAFETY: the factory is alive while the module is. Descriptors belong to it and are only
        // read here, and the index stays below the count. `features` is a list that ends in null.
        unsafe {
            let Some(f) = self.factory.as_ref() else {
                return Vec::new();
            };
            let (Some(count), Some(get)) = (f.get_plugin_count, f.get_plugin_descriptor) else {
                return Vec::new();
            };
            let one = |d: &clap_plugin_descriptor| {
                let mut features = Vec::new();
                let mut at = d.features;
                while !at.is_null() && !(*at).is_null() {
                    features.push(text(*at));
                    at = at.add(1);
                }
                Listed {
                    id: text(d.id),
                    name: text(d.name),
                    vendor: text(d.vendor),
                    version: text(d.version),
                    features,
                }
            };
            (0..count(f))
                .filter_map(|i| get(f, i).as_ref())
                .map(one)
                .filter(|l| !l.id.is_empty())
                .collect()
        }
    }
}

impl Drop for Module {
    fn drop(&mut self) {
        // SAFETY: called once, after every plug-in of the file is gone (they hold the module),
        // while the library is still loaded.
        unsafe {
            if let Some(f) = self.entry.as_ref().and_then(|e| e.deinit) {
                f();
            }
        }
        // As for VST3: plug-ins may leave threads running in their code, so it stays loaded.
        std::mem::forget(self.lib.take());
    }
}

thread_local! {
    /// This thread stands in for the audio thread for a moment (nothing else runs then).
    static AS_AUDIO: Cell<bool> = const { Cell::new(false) };
}

/// What the plug-in reaches through the host pointer it was given.
struct Shared {
    host: clap_host,
    main: ThreadId,
    audio: Mutex<Option<ThreadId>>,
    edits: Arc<Mutex<Vec<Edit>>>,
    /// What the plug-in asked the main thread for.
    callback: AtomicBool,
    restart: AtomicBool,
    flush: AtomicBool,
    closed: AtomicBool,
    /// The plug-in itself, once it is made, and the next number for a timer of its own.
    #[cfg(target_os = "linux")]
    plugin: std::sync::atomic::AtomicPtr<clap_plugin>,
    #[cfg(target_os = "linux")]
    timers: std::sync::atomic::AtomicU32,
}

/// The plug-in and what both halves need of it.
struct Core {
    plugin: *const clap_plugin,
    shared: Box<Shared>,
    /// Each control's own range.
    ranges: HashMap<u32, (f64, f64)>,
    /// Held while the plug-in processes, so the main thread never changes it in the middle.
    turn: Mutex<()>,
    /// Processing was started, on the audio thread.
    running: AtomicBool,
    active: AtomicBool,
    rate: f64,
    params: *const clap_plugin_params,
    _module: Arc<Module>,
}

// SAFETY: CLAP says which of a plug-in's functions belong to which thread and leaves the locking
// between them to the plug-in. Core calls each on the thread it belongs to, or under `turn` with the
// audio thread standing still. The rest of its fields are plain values, atomics and mutexes, and the
// pointers stay valid until the main half destroys the plug-in, after the audio half is gone.
unsafe impl Send for Core {}
// SAFETY: as above.
unsafe impl Sync for Core {}

/// The host's own data behind the pointer a plug-in calls with.
///
/// # Safety
/// `h` is the pointer the host gave the plug-in, while the plug-in is alive.
unsafe fn of<'a>(h: *const clap_host) -> Option<&'a Shared> {
    // SAFETY: host_data points at the Shared that holds this clap_host, which lives in a Box until
    // after the plug-in is destroyed.
    unsafe { h.as_ref()?.host_data.cast::<Shared>().as_ref() }
}

fn edited(s: &Shared, e: Edit) {
    if let Ok(mut all) = s.edits.lock() {
        all.push(e);
    }
}

macro_rules! host_calls {
    ($($name:ident($s:ident $(, $a:ident: $t:ty)*) $(-> $r:ident)? $body:block)*) => {$(
        /// # Safety
        /// Only a plug-in calls this, with the host pointer it was given.
        unsafe extern "C" fn $name(h: *const clap_host $(, $a: $t)*) $(-> $r)? {
            // SAFETY: the plug-in passes back the pointer it was given.
            let Some($s) = (unsafe { of(h) }) else { return Default::default() };
            $body
        }
    )*};
}

host_calls! {
    ask_restart(s) { s.restart.store(true, Ordering::SeqCst); }
    ask_process(_s) {}
    ask_callback(s) { s.callback.store(true, Ordering::SeqCst); }
    rescan(s, _flags: clap_param_rescan_flags) { edited(s, Edit::Dirty); }
    clear(_s, _id: u32, _flags: clap_param_clear_flags) {}
    ask_flush(s) { s.flush.store(true, Ordering::SeqCst); }
    dirty(s) { edited(s, Edit::Dirty); }
    latency_changed(s) { edited(s, Edit::Latency); }
    hints_changed(_s) {}
    ask_size(s, w: u32, h2: u32) -> bool { edited(s, Edit::Resize(w as i32, h2 as i32)); true }
    ask_show(_s) -> bool { false }
    gui_closed(s, _gone: bool) { s.closed.store(true, Ordering::SeqCst); }
    on_main(s) -> bool { std::thread::current().id() == s.main && !AS_AUDIO.with(Cell::get) }
    on_audio(s) -> bool {
        let me = Some(std::thread::current().id());
        AS_AUDIO.with(Cell::get) || s.audio.lock().is_ok_and(|a| *a == me)
    }
}

/// On Linux a plug-in's window asks the host for timers and to hear of its files: see `turns`. The
/// plug-in's side of it is looked up when a turn comes, on the main thread, where it lives.
#[cfg(target_os = "linux")]
mod waits {
    use super::*;
    use crate::turns;
    use clap_sys::ext::{posix_fd_support::*, timer_support::*};
    use std::rc::Rc;

    /// # Safety
    /// `p` is the live plug-in, on the main thread.
    unsafe fn its<T: Copy>(p: *const clap_plugin, id: &CStr) -> Option<T> {
        // SAFETY: as the caller says; the table is the plug-in's own and stays as long as it does.
        unsafe {
            let get = p.as_ref()?.get_extension?;
            get(p, id.as_ptr()).cast::<T>().as_ref().copied()
        }
    }

    host_calls! {
        add_timer(s, ms: u32, id: *mut u32) -> bool {
            if id.is_null() {
                return false;
            }
            let n = s.timers.fetch_add(1, Ordering::SeqCst);
            let p = s.plugin.load(Ordering::SeqCst);
            // SAFETY: the plug-in's own number to write to, checked.
            unsafe { *id = n };
            turns::add_timer((ptr::from_ref(s) as usize, n), u64::from(ms), Rc::new(move |n| {
                // SAFETY: its turns are taken out before the plug-in is destroyed (see Drop).
                unsafe {
                    if let Some(f) = its::<clap_plugin_timer_support>(p, CLAP_EXT_TIMER_SUPPORT)
                        .and_then(|t| t.on_timer)
                    {
                        f(p, n);
                    }
                }
            }));
            true
        }
        drop_timer(s, id: u32) -> bool {
            let me = ptr::from_ref(s) as usize;
            turns::drop_timers(|w| w == (me, id))
        }
        add_fd(s, fd: i32, flags: u32) -> bool {
            let p = s.plugin.load(Ordering::SeqCst);
            turns::add_file((ptr::from_ref(s) as usize, 0), fd, flags, Rc::new(move |now| {
                // SAFETY: as above.
                unsafe {
                    if let Some(f) =
                        its::<clap_plugin_posix_fd_support>(p, CLAP_EXT_POSIX_FD_SUPPORT)
                            .and_then(|t| t.on_fd)
                    {
                        f(p, fd, now);
                    }
                }
            }));
            true
        }
        change_fd(s, fd: i32, flags: u32) -> bool {
            turns::change_file(ptr::from_ref(s) as usize, fd, flags)
        }
        drop_fd(s, fd: i32) -> bool {
            let me = ptr::from_ref(s) as usize;
            turns::drop_files(|w, f| w.0 == me && f == fd)
        }
    }

    pub static TIMERS: clap_host_timer_support = clap_host_timer_support {
        register_timer: Some(add_timer),
        unregister_timer: Some(drop_timer),
    };
    pub static FILES: clap_host_posix_fd_support = clap_host_posix_fd_support {
        register_fd: Some(add_fd),
        modify_fd: Some(change_fd),
        unregister_fd: Some(drop_fd),
    };

    pub fn find(id: &CStr) -> *const c_void {
        if id == CLAP_EXT_TIMER_SUPPORT {
            ptr::from_ref(&TIMERS).cast()
        } else if id == CLAP_EXT_POSIX_FD_SUPPORT {
            ptr::from_ref(&FILES).cast()
        } else {
            ptr::null()
        }
    }
}

/// # Safety
/// Only a plug-in calls this, with the host pointer and a C string.
unsafe extern "C" fn extension(_: *const clap_host, id: *const c_char) -> *const c_void {
    static PARAMS: clap_host_params = clap_host_params {
        rescan: Some(rescan),
        clear: Some(clear),
        request_flush: Some(ask_flush),
    };
    static STATE: clap_host_state = clap_host_state {
        mark_dirty: Some(dirty),
    };
    static LATENCY: clap_host_latency = clap_host_latency {
        changed: Some(latency_changed),
    };
    static GUI: clap_host_gui = clap_host_gui {
        resize_hints_changed: Some(hints_changed),
        request_resize: Some(ask_size),
        request_show: Some(ask_show),
        request_hide: Some(ask_show),
        closed: Some(gui_closed),
    };
    static THREADS: clap_host_thread_check = clap_host_thread_check {
        is_main_thread: Some(on_main),
        is_audio_thread: Some(on_audio),
    };
    if id.is_null() {
        return ptr::null();
    }
    // SAFETY: a C string that lives through the call.
    let id = unsafe { CStr::from_ptr(id) };
    let all: [(&CStr, *const c_void); 5] = [
        (CLAP_EXT_PARAMS, ptr::from_ref(&PARAMS).cast()),
        (CLAP_EXT_STATE, ptr::from_ref(&STATE).cast()),
        (CLAP_EXT_LATENCY, ptr::from_ref(&LATENCY).cast()),
        (CLAP_EXT_GUI, ptr::from_ref(&GUI).cast()),
        (CLAP_EXT_THREAD_CHECK, ptr::from_ref(&THREADS).cast()),
    ];
    #[cfg(target_os = "linux")]
    if !waits::find(id).is_null() {
        return waits::find(id);
    }
    let found = all.iter().find(|e| e.0 == id);
    found.map_or(ptr::null(), |e| e.1)
}

impl Core {
    fn p(&self) -> &clap_plugin {
        // SAFETY: checked not null when it was made, and alive until Plugin is dropped, which is
        // after Audio, the only other holder.
        unsafe { &*self.plugin }
    }

    fn ext<T>(&self, id: &CStr) -> Option<&T> {
        // SAFETY: the plug-in is initialized. What it gives for an id is a table of that id's type
        // that lives as long as the plug-in.
        unsafe {
            let get = self.p().get_extension?;
            get(self.plugin, id.as_ptr()).cast::<T>().as_ref()
        }
    }

    fn alone(&self) -> MutexGuard<'_, ()> {
        self.turn.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Runs `f` as the audio thread, while the real one stands still.
    fn as_audio<T>(&self, f: impl FnOnce() -> T) -> T {
        let _turn = self.alone();
        AS_AUDIO.with(|a| a.set(true));
        let out = f();
        AS_AUDIO.with(|a| a.set(false));
        out
    }

    fn stop(&self) {
        if self.running.swap(false, Ordering::SeqCst) {
            // SAFETY: processing was started; called as the audio thread.
            unsafe {
                if let Some(f) = self.p().stop_processing {
                    f(self.plugin);
                }
            }
        }
    }

    fn activate(&self) -> bool {
        // SAFETY: on the main thread, with the plug-in initialized and not active.
        let on = unsafe {
            self.p()
                .activate
                .is_some_and(|f| f(self.plugin, self.rate, 1, MAX_BLOCK as u32))
        };
        self.active.store(on, Ordering::SeqCst);
        on
    }

    fn deactivate(&self) {
        if !self.active.swap(false, Ordering::SeqCst) {
            return;
        }
        // SAFETY: on the main thread, active, with processing stopped.
        unsafe {
            if let Some(f) = self.p().deactivate {
                f(self.plugin);
            }
        }
    }

    fn own(&self, id: u32, share: f64) -> f64 {
        let (lo, hi) = self.ranges.get(&id).copied().unwrap_or((0.0, 1.0));
        lo + share.clamp(0.0, 1.0) * (hi - lo)
    }

    fn share(&self, id: u32, value: f64) -> f64 {
        let (lo, hi) = self.ranges.get(&id).copied().unwrap_or((0.0, 1.0));
        if hi > lo {
            ((value - lo) / (hi - lo)).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Hands changes to the plug-in, and takes its own, without any sound.
    fn flush(&self, changes: &[(u32, f64)]) {
        let mut events = Events::default();
        for (id, v) in changes {
            events.param(*id, self.own(*id, *v));
        }
        // SAFETY: called as the audio thread while the plug-in is active. The lists live on this
        // stack through the call.
        unsafe {
            let Some(f) = self.params.as_ref().and_then(|p| p.flush) else {
                return;
            };
            f(self.plugin, &events.list(), &self.taken());
        }
    }

    /// Where the plug-in puts events of its own: control moves made in its window.
    fn taken(&self) -> clap_output_events {
        /// # Safety
        /// Only the plug-in calls this, with the list it was given and an event of its own.
        unsafe extern "C" fn push(
            list: *const clap_output_events,
            event: *const clap_event_header,
        ) -> bool {
            // SAFETY: ctx is the Core that made the list, alive through the call that passed it.
            // An event of the core space with this type is a clap_event_param_value.
            unsafe {
                let (Some(l), Some(e)) = (list.as_ref(), event.as_ref()) else {
                    return false;
                };
                let Some(core) = l.ctx.cast::<Core>().as_ref() else {
                    return false;
                };
                if e.space_id == CLAP_CORE_EVENT_SPACE_ID && e.type_ == CLAP_EVENT_PARAM_VALUE {
                    let v = &*event.cast::<clap_event_param_value>();
                    let share = core.share(v.param_id, v.value);
                    edited(&core.shared, Edit::Shown(v.param_id, share));
                }
            }
            true
        }
        clap_output_events {
            ctx: ptr::from_ref(self).cast_mut().cast(),
            try_push: Some(push),
        }
    }
}

#[derive(Clone, Copy)]
enum Ev {
    Param(clap_event_param_value),
    Note(clap_event_note),
    Midi(clap_event_midi),
}

/// The events of one block, in time order.
#[derive(Default)]
struct Events(Vec<Ev>);

fn header<T>(kind: clap_event_type, time: u32) -> clap_event_header {
    clap_event_header {
        size: size_of::<T>() as u32,
        time,
        space_id: CLAP_CORE_EVENT_SPACE_ID,
        type_: kind,
        flags: 0,
    }
}

impl Events {
    fn param(&mut self, id: u32, value: f64) {
        self.0.push(Ev::Param(clap_event_param_value {
            header: header::<clap_event_param_value>(CLAP_EVENT_PARAM_VALUE, 0),
            param_id: id,
            cookie: ptr::null_mut(),
            note_id: -1,
            port_index: -1,
            channel: -1,
            key: -1,
            value,
        }));
    }

    fn note(&mut self, n: &NoteEvent, time: u32, midi: bool) {
        let key = n.pitch.min(127);
        let velocity = n.velocity.clamp(0.0, 1.0);
        self.0.push(if midi {
            let status = if n.on { 0x90 } else { 0x80 };
            Ev::Midi(clap_event_midi {
                header: header::<clap_event_midi>(CLAP_EVENT_MIDI, time),
                port_index: 0,
                data: [status, key, (velocity * 127.0).round().max(1.0) as u8],
            })
        } else {
            let kind = if n.on {
                CLAP_EVENT_NOTE_ON
            } else {
                CLAP_EVENT_NOTE_OFF
            };
            Ev::Note(clap_event_note {
                header: header::<clap_event_note>(kind, time),
                note_id: i32::from(key),
                port_index: 0,
                channel: 0,
                key: i16::from(key),
                velocity: f64::from(velocity),
            })
        });
    }

    /// The list as the plug-in reads it. It borrows this one: use it only while this lives.
    fn list(&self) -> clap_input_events {
        /// # Safety
        /// Only the plug-in calls this, with the list it was given.
        unsafe extern "C" fn size(l: *const clap_input_events) -> u32 {
            // SAFETY: ctx is the Events that made the list, alive through the call.
            unsafe { l.as_ref().and_then(|l| l.ctx.cast::<Events>().as_ref()) }
                .map_or(0, |e| e.0.len() as u32)
        }
        /// # Safety
        /// As above.
        unsafe extern "C" fn get(l: *const clap_input_events, i: u32) -> *const clap_event_header {
            // SAFETY: as above. The event stays where it is until the call is over.
            let all = unsafe { l.as_ref().and_then(|l| l.ctx.cast::<Events>().as_ref()) };
            match all.and_then(|e| e.0.get(i as usize)) {
                Some(Ev::Param(p)) => &p.header,
                Some(Ev::Note(n)) => &n.header,
                Some(Ev::Midi(m)) => &m.header,
                None => ptr::null(),
            }
        }
        clap_input_events {
            ctx: ptr::from_ref(self).cast_mut().cast(),
            size: Some(size),
            get: Some(get),
        }
    }
}

/// The half on the main thread.
pub struct Plugin {
    core: Arc<Core>,
    pub edits: Arc<Mutex<Vec<Edit>>>,
    pub latency: u32,
    pub params: Vec<ParamInfo>,
    pub instrument: bool,
    /// It has a second input, a key it can listen to.
    pub keyed: bool,
}

/// The half on the audio thread.
pub struct Audio {
    core: Arc<Core>,
    /// Channels per input and output port. Port 0 is the main one.
    in_bufs: Vec<Vec<Vec<f32>>>,
    out_bufs: Vec<Vec<Vec<f32>>>,
    /// How it takes notes: not at all, as CLAP notes, or as MIDI.
    notes: Option<bool>,
    time: i64,
    tempo: Tempo,
    pub from_editor: Arc<Mutex<Vec<(u32, f64)>>>,
}

impl Plugin {
    pub fn load_from(
        module: Arc<Module>,
        id: &str,
        rate: f64,
        state: Option<&str>,
    ) -> Result<(Plugin, Audio), String> {
        let edits = Arc::new(Mutex::new(Vec::new()));
        let mut shared = Box::new(Shared {
            host: clap_host {
                clap_version: CLAP_VERSION,
                host_data: ptr::null_mut(),
                name: c"Altered Audio Editor".as_ptr(),
                vendor: c"The GCRN".as_ptr(),
                url: c"https://thegcrn.com".as_ptr(),
                version: c"1.0".as_ptr(),
                get_extension: Some(extension),
                request_restart: Some(ask_restart),
                request_process: Some(ask_process),
                request_callback: Some(ask_callback),
            },
            main: std::thread::current().id(),
            audio: Mutex::new(None),
            edits: edits.clone(),
            callback: AtomicBool::new(false),
            restart: AtomicBool::new(false),
            flush: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            #[cfg(target_os = "linux")]
            plugin: Default::default(),
            #[cfg(target_os = "linux")]
            timers: Default::default(),
        });
        shared.host.host_data = ptr::from_ref(&*shared).cast_mut().cast();
        let want = CString::new(id).map_err(|_| "Bad plug-in id.")?;
        crate::stage("creating it");
        // SAFETY: the factory is alive (the module is held), and the host struct and the id outlive
        // the call. The host struct stays in its Box for as long as the plug-in lives.
        let plugin = unsafe {
            let f = module
                .factory
                .as_ref()
                .ok_or("The file holds no plug-ins.")?;
            let make = f.create_plugin.ok_or("The plug-in could not be created.")?;
            make(f, &shared.host, want.as_ptr())
        };
        if plugin.is_null() {
            return Err("The plug-in could not be created.".into());
        }
        #[cfg(target_os = "linux")]
        shared.plugin.store(plugin.cast_mut(), Ordering::SeqCst);
        let mut core = Core {
            plugin,
            shared,
            ranges: HashMap::new(),
            turn: Mutex::new(()),
            running: AtomicBool::new(false),
            active: AtomicBool::new(false),
            rate,
            params: ptr::null(),
            _module: module,
        };
        crate::stage("starting it");
        // SAFETY: called once on a new plug-in, on the main thread. One that fails is destroyed.
        unsafe {
            if !core.p().init.is_some_and(|f| f(plugin)) {
                if let Some(f) = core.p().destroy {
                    f(plugin);
                }
                return Err("The plug-in would not start.".into());
            }
        }
        crate::stage("handing over its settings");
        if let Some(data) = state.and_then(base64_decode) {
            read_state(&core, &data);
        }
        crate::stage("reading its controls");
        core.params = core
            .ext::<clap_plugin_params>(CLAP_EXT_PARAMS)
            .map_or(ptr::null(), ptr::from_ref);
        let params = read_params(&mut core);
        crate::stage("setting up its inputs and outputs");
        let (ins, outs) = (ports(&core, true), ports(&core, false));
        let notes = takes_notes(&core);
        crate::stage("switching it on");
        let on = core.activate();
        let core = Arc::new(core);
        let latency = latency_of(&core);
        // From here on, dropping it switches it off and destroys it.
        let p = Plugin {
            core: core.clone(),
            edits,
            latency,
            params,
            instrument: notes.is_some() && ins.is_empty(),
            keyed: ins.len() > 1,
        };
        if !on {
            return Err("The plug-in would not run at this sample rate.".into());
        }
        let room = |all: &[usize]| {
            let port = |n: &usize| vec![vec![0.0f32; MAX_BLOCK]; *n];
            all.iter().map(port).collect::<Vec<_>>()
        };
        let audio = Audio {
            in_bufs: room(&ins),
            out_bufs: room(&outs),
            core,
            notes,
            time: 0,
            tempo: Tempo::default(),
            from_editor: Arc::new(Mutex::new(Vec::new())),
        };
        Ok((p, audio))
    }

    /// Does what the plug-in asked the main thread for since the last time.
    pub fn tick(&self) {
        let c = &self.core;
        let s = &c.shared;
        if s.callback.swap(false, Ordering::SeqCst) {
            // SAFETY: on the main thread, as asked.
            unsafe {
                if let Some(f) = c.p().on_main_thread {
                    f(c.plugin);
                }
            }
        }
        if s.flush.swap(false, Ordering::SeqCst) {
            c.as_audio(|| c.flush(&[]));
        }
        if s.restart.swap(false, Ordering::SeqCst) {
            c.as_audio(|| c.stop());
            let _turn = c.alone();
            c.deactivate();
            c.activate();
            edited(s, Edit::Latency);
        }
    }

    pub fn state(&self) -> String {
        /// # Safety
        /// Only the plug-in calls this, with the stream it was given and `size` bytes.
        unsafe extern "C" fn write(s: *const clap_ostream, buf: *const c_void, size: u64) -> i64 {
            // SAFETY: ctx is the Vec below, alive through the save, and used by nobody else then.
            unsafe {
                let Some(out) = s.as_ref().and_then(|s| s.ctx.cast::<Vec<u8>>().as_mut()) else {
                    return -1;
                };
                if buf.is_null() {
                    return -1;
                }
                out.extend_from_slice(std::slice::from_raw_parts(buf.cast(), size as usize));
            }
            size as i64
        }
        let mut data: Vec<u8> = Vec::new();
        let stream = clap_ostream {
            ctx: ptr::from_mut(&mut data).cast(),
            write: Some(write),
        };
        let ext = self.core.ext::<clap_plugin_state>(CLAP_EXT_STATE);
        let Some(save) = ext.and_then(|e| e.save) else {
            return String::new();
        };
        // SAFETY: on the main thread. The stream and what it writes into outlive the call.
        let ok = unsafe { save(self.core.plugin, &stream) };
        if ok {
            base64_encode(&data)
        } else {
            String::new()
        }
    }

    pub fn latency_now(&self) -> u32 {
        latency_of(&self.core)
    }

    pub fn has_window(&self) -> bool {
        self.core.ext::<clap_plugin_gui>(CLAP_EXT_GUI).is_some()
    }

    /// The plug-in and its window functions, for the window that holds them.
    pub(crate) fn gui(&self) -> Option<(*const clap_plugin, clap_plugin_gui)> {
        let g = self.core.ext::<clap_plugin_gui>(CLAP_EXT_GUI)?;
        Some((self.core.plugin, *g))
    }
}

impl Drop for Plugin {
    fn drop(&mut self) {
        let c = &self.core;
        c.as_audio(|| c.stop());
        c.deactivate();
        // SAFETY: on the main thread, once, with the audio half gone (the host drops it first) and
        // the plug-in switched off. Nothing uses it after this.
        unsafe {
            if let Some(f) = c.p().destroy {
                f(c.plugin);
            }
        }
        // It may take its own turns out as it goes. Any it forgot go here.
        #[cfg(target_os = "linux")]
        {
            let me = ptr::from_ref::<Shared>(&c.shared) as usize;
            crate::turns::drop_timers(|w| w.0 == me);
            crate::turns::drop_files(|w, _| w.0 == me);
        }
    }
}

fn latency_of(c: &Core) -> u32 {
    let ext = c.ext::<clap_plugin_latency>(CLAP_EXT_LATENCY);
    // SAFETY: on the main thread with the plug-in active.
    ext.and_then(|e| e.get)
        .map_or(0, |f| unsafe { f(c.plugin) })
}

fn read_state(c: &Core, data: &[u8]) {
    struct Left<'a>(&'a [u8]);
    /// # Safety
    /// Only the plug-in calls this, with the stream it was given and room for `size` bytes.
    unsafe extern "C" fn read(s: *const clap_istream, buf: *mut c_void, size: u64) -> i64 {
        // SAFETY: ctx is the Left below, alive through the load. The copy is no longer than either
        // side.
        unsafe {
            let Some(left) = s.as_ref().and_then(|s| s.ctx.cast::<Left>().as_mut()) else {
                return -1;
            };
            if buf.is_null() {
                return -1;
            }
            let n = left.0.len().min(size as usize);
            ptr::copy_nonoverlapping(left.0.as_ptr(), buf.cast(), n);
            left.0 = &left.0[n..];
            n as i64
        }
    }
    let mut left = Left(data);
    let stream = clap_istream {
        ctx: ptr::from_mut(&mut left).cast(),
        read: Some(read),
    };
    let ext = c.ext::<clap_plugin_state>(CLAP_EXT_STATE);
    if let Some(load) = ext.and_then(|e| e.load) {
        // SAFETY: on the main thread. The stream and its data outlive the call.
        unsafe { load(c.plugin, &stream) };
    }
}

/// Every control the plug-in lists, and in `c` the range of each.
fn read_params(c: &mut Core) -> Vec<ParamInfo> {
    // SAFETY: the params table lives as long as the plug-in.
    let Some(ext) = (unsafe { c.params.as_ref() }) else {
        return Vec::new();
    };
    let (Some(count), Some(get)) = (ext.count, ext.get_info) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    // SAFETY: on the main thread. clap_param_info is plain data, so zeroed is valid, and the
    // plug-in only writes into the one on this stack, for an index below its count.
    unsafe {
        for i in 0..count(c.plugin) {
            let mut p: clap_param_info = std::mem::zeroed();
            if !get(c.plugin, i, &mut p) {
                continue;
            }
            c.ranges.insert(p.id, (p.min_value, p.max_value));
            let steps = if p.flags & CLAP_PARAM_IS_STEPPED != 0 {
                (p.max_value - p.min_value).round().clamp(1.0, 10_000.0) as i32
            } else {
                0
            };
            out.push(ParamInfo {
                id: p.id,
                title: field(&p.name),
                units: String::new(),
                steps,
                default: c.share(p.id, p.default_value),
                hidden: p.flags & (CLAP_PARAM_IS_HIDDEN | CLAP_PARAM_IS_READONLY) != 0,
            });
        }
    }
    out
}

/// The channels of each input or output port.
fn ports(c: &Core, input: bool) -> Vec<usize> {
    let ext = c.ext::<clap_plugin_audio_ports>(CLAP_EXT_AUDIO_PORTS);
    let Some((count, get)) = ext.and_then(|e| Some((e.count?, e.get?))) else {
        return Vec::new();
    };
    // SAFETY: on the main thread. The info is plain data the plug-in writes into, for an index
    // below its count.
    unsafe {
        (0..count(c.plugin, input))
            .map(|i| {
                let mut p: clap_audio_port_info = std::mem::zeroed();
                let ok = get(c.plugin, i, input, &mut p);
                if ok {
                    p.channel_count.min(64) as usize
                } else {
                    0
                }
            })
            .collect()
    }
}

/// None when it takes no notes. Otherwise whether it wants them as MIDI.
fn takes_notes(c: &Core) -> Option<bool> {
    let ext = c.ext::<clap_plugin_note_ports>(CLAP_EXT_NOTE_PORTS)?;
    let (count, get) = (ext.count?, ext.get?);
    // SAFETY: as for the audio ports.
    unsafe {
        if count(c.plugin, true) == 0 {
            return None;
        }
        let mut p: clap_note_port_info = std::mem::zeroed();
        get(c.plugin, 0, true, &mut p).then_some(p.supported_dialects & CLAP_NOTE_DIALECT_CLAP == 0)
    }
}

impl Audio {
    /// Processes interleaved stereo in place, as the VST3 half does.
    pub fn process(
        &mut self,
        position: i64,
        changes: &[(u32, f64)],
        notes: &[NoteEvent],
        io: &mut [f32],
        key: &[f32],
    ) {
        if position >= 0 {
            self.time = position;
        }
        for (i, chunk) in io.chunks_mut(MAX_BLOCK * 2).enumerate() {
            let mut events = Events::default();
            let own = |id: u32, v: f64| self.core.own(id, v);
            if let Ok(mut e) = self.from_editor.lock() {
                for (id, v) in e.drain(..) {
                    events.param(id, own(id, v));
                }
            }
            if i == 0 {
                for (id, v) in changes {
                    events.param(*id, own(*id, *v));
                }
            }
            let from = (i * MAX_BLOCK) as u32;
            let to = from + (chunk.len() / 2) as u32;
            if let Some(midi) = self.notes {
                let mut mine: Vec<_> = notes
                    .iter()
                    .filter(|n| (from..to).contains(&n.offset))
                    .collect();
                mine.sort_by_key(|n| n.offset);
                for n in mine {
                    events.note(n, n.offset - from, midi);
                }
            }
            let at = i * MAX_BLOCK * 2;
            let key = key.get(at..at + chunk.len()).unwrap_or(&[]);
            self.block(&events, chunk, key);
        }
    }

    pub fn set_tempo(&mut self, tempo: Tempo) {
        self.tempo = Tempo {
            bpm: tempo.bpm.clamp(1.0, 999.0),
            beats_per_bar: tempo.beats_per_bar.clamp(1, 32),
            beat_unit: tempo.beat_unit.clamp(1, 32),
            ..tempo
        };
    }

    fn transport(&self) -> clap_event_transport {
        let t = self.tempo;
        let seconds = self.time as f64 / self.core.rate;
        let beats = t.start_music + (self.time - t.start) as f64 / self.core.rate * t.bpm / 60.0;
        // Tempo stretches start on a bar, so bars count from there.
        let bar = f64::from(t.beats_per_bar) * 4.0 / f64::from(t.beat_unit);
        let bars = ((beats - t.start_music) / bar).floor().max(0.0);
        let fixed = |v: f64| (v * CLAP_BEATTIME_FACTOR as f64).round() as i64;
        clap_event_transport {
            header: header::<clap_event_transport>(CLAP_EVENT_TRANSPORT, 0),
            flags: CLAP_TRANSPORT_HAS_TEMPO
                | CLAP_TRANSPORT_HAS_BEATS_TIMELINE
                | CLAP_TRANSPORT_HAS_SECONDS_TIMELINE
                | CLAP_TRANSPORT_HAS_TIME_SIGNATURE
                | CLAP_TRANSPORT_IS_PLAYING,
            song_pos_beats: fixed(beats),
            song_pos_seconds: fixed(seconds),
            tempo: t.bpm,
            tempo_inc: 0.0,
            loop_start_beats: 0,
            loop_end_beats: 0,
            loop_start_seconds: 0,
            loop_end_seconds: 0,
            bar_start: fixed(t.start_music + bars * bar),
            bar_number: bars as i32,
            tsig_num: t.beats_per_bar as u16,
            tsig_denom: t.beat_unit as u16,
        }
    }

    fn block(&mut self, events: &Events, io: &mut [f32], key: &[f32]) {
        let n = io.len() / 2;
        if n == 0 {
            return;
        }
        // Main input and the key on the second: stereo as it is, mono as the average. Other ports
        // hear nothing.
        for (b, port) in self.in_bufs.iter_mut().enumerate() {
            let mono = port.len() == 1;
            for (c, ch) in port.iter_mut().enumerate() {
                let ch = &mut ch[..n];
                let from: &[f32] = match b {
                    0 => io,
                    1 => key,
                    _ => &[],
                };
                if from.is_empty() || c >= 2 {
                    ch.fill(0.0);
                    continue;
                }
                for (s, f) in ch.iter_mut().zip(from.as_chunks::<2>().0) {
                    *s = if mono { (f[0] + f[1]) * 0.5 } else { f[c] };
                }
            }
        }
        for ch in self.out_bufs.iter_mut().flatten() {
            ch[..n].fill(0.0);
        }
        let pointers = |bufs: &mut Vec<Vec<Vec<f32>>>| -> Vec<Vec<*mut f32>> {
            let port = |p: &mut Vec<Vec<f32>>| p.iter_mut().map(|c| c.as_mut_ptr()).collect();
            bufs.iter_mut().map(port).collect()
        };
        let mut in_ptrs = pointers(&mut self.in_bufs);
        let mut out_ptrs = pointers(&mut self.out_bufs);
        let port = |p: &mut Vec<*mut f32>| clap_audio_buffer {
            data32: p.as_mut_ptr(),
            data64: ptr::null_mut(),
            channel_count: p.len() as u32,
            latency: 0,
            constant_mask: 0,
        };
        let ins: Vec<clap_audio_buffer> = in_ptrs.iter_mut().map(port).collect();
        let mut outs: Vec<clap_audio_buffer> = out_ptrs.iter_mut().map(port).collect();
        let transport = self.transport();
        let core = &self.core;
        let (list, taken) = (events.list(), core.taken());
        let data = clap_process {
            steady_time: self.time.max(0),
            frames_count: n as u32,
            transport: &transport,
            audio_inputs: ins.as_ptr(),
            audio_outputs: outs.as_mut_ptr(),
            audio_inputs_count: ins.len() as u32,
            audio_outputs_count: outs.len() as u32,
            in_events: &list,
            out_events: &taken,
        };
        let ok = {
            let _turn = core.alone();
            self.start();
            // SAFETY: on the audio thread, active and started. Every pointer is to a buffer, list or
            // struct of this call or of self, as long as declared, and outlives the call.
            core.running.load(Ordering::SeqCst)
                && unsafe {
                    let run = core.p().process;
                    run.is_some_and(|f| f(core.plugin, &data) != CLAP_PROCESS_ERROR)
                }
        };
        self.time += n as i64;
        let Some(main) = self.out_bufs.first().filter(|_| ok) else {
            return;
        };
        for (i, f) in io.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            match main.as_slice() {
                [] => {}
                [m] => *f = [m[i], m[i]],
                [l, r, ..] => *f = [l[i], r[i]],
            }
        }
    }

    /// Says which thread this is, and starts processing where it is not going yet.
    fn start(&self) {
        let c = &self.core;
        if c.running.load(Ordering::SeqCst) || !c.active.load(Ordering::SeqCst) {
            return;
        }
        if let Ok(mut a) = c.shared.audio.lock() {
            *a = Some(std::thread::current().id());
        }
        // SAFETY: on the audio thread with the plug-in active and not processing.
        let ok = unsafe { c.p().start_processing.is_none_or(|f| f(c.plugin)) };
        c.running.store(ok, Ordering::SeqCst);
    }

    /// Hands waiting control changes over without any sound.
    pub fn flush(&mut self, changes: &[(u32, f64)]) {
        let mut all: Vec<(u32, f64)> = Vec::new();
        if let Ok(mut e) = self.from_editor.lock() {
            all.append(&mut e);
        }
        all.extend_from_slice(changes);
        if !all.is_empty() {
            self.core.as_audio(|| self.core.flush(&all));
        }
    }

    /// Clears the plug-in's memory, as after a jump.
    pub fn reset(&mut self) {
        let c = &self.core;
        c.as_audio(|| {
            // SAFETY: on the audio thread with the plug-in active.
            unsafe {
                if let Some(f) = c.p().reset {
                    f(c.plugin);
                }
            }
        });
        self.time = 0;
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.core.as_audio(|| self.core.stop());
    }
}
