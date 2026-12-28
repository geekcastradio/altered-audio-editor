// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The CLAP test plug-ins (see Cargo.toml). They also check their host: called on the wrong
//! thread, or processed without being switched on, they put out a wrong level that a test sees.

#![allow(clippy::missing_safety_doc, non_upper_case_globals)]

use std::ffi::{c_char, c_void, CStr};
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};

use clap_sys::entry::clap_plugin_entry;
use clap_sys::events::*;
use clap_sys::ext::audio_ports::*;
use clap_sys::ext::latency::*;
use clap_sys::ext::note_ports::*;
use clap_sys::ext::params::*;
use clap_sys::ext::state::*;
use clap_sys::ext::thread_check::*;
use clap_sys::factory::plugin_factory::*;
use clap_sys::host::clap_host;
use clap_sys::plugin::{clap_plugin, clap_plugin_descriptor};
use clap_sys::process::*;
use clap_sys::stream::*;
use clap_sys::version::{clap_version, CLAP_VERSION};

const LOOK_AHEAD: usize = 32;
const GAIN: u32 = 7;
/// The level that says the host did something wrong.
const WRONG: f32 = 9.0;

struct Names([*const c_char; 3]);
unsafe impl Sync for Names {}
static EFFECT: Names = Names([
    c"audio-effect".as_ptr(),
    c"compressor".as_ptr(),
    ptr::null(),
]);
static MAKES: Names = Names([c"instrument".as_ptr(), c"stereo".as_ptr(), ptr::null()]);

const fn describe(
    id: &'static CStr,
    name: &'static CStr,
    f: &'static Names,
) -> clap_plugin_descriptor {
    clap_plugin_descriptor {
        clap_version: CLAP_VERSION,
        id: id.as_ptr(),
        name: name.as_ptr(),
        vendor: c"The GCRN".as_ptr(),
        url: ptr::null(),
        manual_url: ptr::null(),
        support_url: ptr::null(),
        version: c"1.2".as_ptr(),
        description: ptr::null(),
        features: f.0.as_ptr(),
    }
}
static LIST: [clap_plugin_descriptor; 2] = [
    describe(c"com.thegcrn.test-gain", c"Altered Test Clap Gain", &EFFECT),
    describe(c"com.thegcrn.test-tone", c"Altered Test Clap Tone", &MAKES),
];

struct Me {
    plugin: clap_plugin,
    host: *const clap_host,
    tone: bool,
    db: f64,
    held: i32,
    called: AtomicBool,
    on: bool,
    going: bool,
    late: Vec<[f32; 2]>,
}

unsafe fn me<'a>(p: *const clap_plugin) -> &'a mut Me {
    &mut *((*p).plugin_data as *mut Me)
}

unsafe fn thread(p: *const clap_plugin, audio: bool) -> bool {
    let h = me(p).host;
    let e = (*h).get_extension.unwrap()(h, CLAP_EXT_THREAD_CHECK.as_ptr())
        as *const clap_host_thread_check;
    let ask = if audio {
        (*e).is_audio_thread
    } else {
        (*e).is_main_thread
    };
    ask.unwrap()(h)
}

unsafe extern "C" fn init(p: *const clap_plugin) -> bool {
    let h = me(p).host;
    (*h).request_callback.unwrap()(h);
    thread(p, false)
}
unsafe extern "C" fn destroy(p: *const clap_plugin) {
    drop(Box::from_raw((*p).plugin_data as *mut Me));
}
unsafe extern "C" fn activate(p: *const clap_plugin, _: f64, _: u32, _: u32) -> bool {
    me(p).on = thread(p, false);
    me(p).on
}
unsafe extern "C" fn deactivate(p: *const clap_plugin) {
    me(p).on = false;
}
unsafe extern "C" fn start(p: *const clap_plugin) -> bool {
    me(p).going = me(p).on && thread(p, true);
    me(p).going
}
unsafe extern "C" fn stop(p: *const clap_plugin) {
    me(p).going = false;
}
unsafe extern "C" fn reset(p: *const clap_plugin) {
    me(p).late = vec![[0.0; 2]; LOOK_AHEAD];
}
unsafe extern "C" fn on_main(p: *const clap_plugin) {
    me(p).called.store(thread(p, false), Ordering::SeqCst);
}

unsafe fn take(p: *const clap_plugin, e: *const clap_event_header) {
    match (*e).type_ {
        CLAP_EVENT_PARAM_VALUE => {
            let v = &*(e as *const clap_event_param_value);
            if v.param_id == GAIN {
                me(p).db = v.value;
            }
        }
        CLAP_EVENT_NOTE_ON => me(p).held += 1,
        CLAP_EVENT_NOTE_OFF => me(p).held -= 1,
        _ => {}
    }
}

unsafe extern "C" fn process(p: *const clap_plugin, d: *const clap_process) -> clap_process_status {
    let d = &*d;
    let good = me(p).going && thread(p, true) && (*d.transport).tempo > 0.0;
    let list = d.in_events;
    let n = (*list).size.unwrap()(list);
    let mut next = 0;
    let out = &*d.audio_outputs;
    for i in 0..d.frames_count as usize {
        while next < n {
            let e = (*list).get.unwrap()(list, next);
            if (*e).time as usize > i {
                break;
            }
            take(p, e);
            next += 1;
        }
        let v = if !good {
            [WRONG; 2]
        } else if me(p).tone {
            [me(p).held as f32 * 0.25; 2]
        } else {
            let input = &*d.audio_inputs;
            let g = 10f64.powf(me(p).db / 20.0) as f32;
            let late = &mut me(p).late;
            late.push([*(*input.data32).add(i), *(*input.data32.add(1)).add(i)]);
            let s = late.remove(0);
            // The second port is a key, whose sound is added at half level.
            let key = &*d.audio_inputs.add(1);
            [0, 1].map(|c| s[c] * g + *(*key.data32.add(c)).add(i) * 0.5)
        };
        for (c, s) in v.iter().enumerate().take(out.channel_count as usize) {
            *(*out.data32.add(c)).add(i) = *s;
        }
    }
    CLAP_PROCESS_CONTINUE
}

fn put(to: &mut [c_char], text: &str) {
    for (a, b) in to.iter_mut().zip(text.bytes().chain(Some(0))) {
        *a = b as c_char;
    }
}

unsafe extern "C" fn port_count(p: *const clap_plugin, input: bool) -> u32 {
    match (input, me(p).tone) {
        (true, true) => 0,
        (true, false) => 2,
        _ => 1,
    }
}
unsafe extern "C" fn port(
    _: *const clap_plugin,
    n: u32,
    _: bool,
    i: *mut clap_audio_port_info,
) -> bool {
    (*i).channel_count = 2;
    (*i).flags = if n == 0 { CLAP_AUDIO_PORT_IS_MAIN } else { 0 };
    true
}
unsafe extern "C" fn note_count(p: *const clap_plugin, input: bool) -> u32 {
    u32::from(input && me(p).tone)
}
unsafe extern "C" fn note_port(
    _: *const clap_plugin,
    _: u32,
    _: bool,
    i: *mut clap_note_port_info,
) -> bool {
    (*i).supported_dialects = CLAP_NOTE_DIALECT_CLAP;
    true
}
unsafe extern "C" fn param_count(p: *const clap_plugin) -> u32 {
    u32::from(!me(p).tone)
}
unsafe extern "C" fn param(_: *const clap_plugin, _: u32, i: *mut clap_param_info) -> bool {
    (*i).id = GAIN;
    (*i).flags = CLAP_PARAM_IS_AUTOMATABLE;
    put(&mut (*i).name, "Gain");
    (*i).min_value = -24.0;
    (*i).max_value = 24.0;
    (*i).default_value = 0.0;
    true
}
unsafe extern "C" fn value(p: *const clap_plugin, _: u32, out: *mut f64) -> bool {
    *out = me(p).db;
    true
}
unsafe extern "C" fn flush(
    p: *const clap_plugin,
    i: *const clap_input_events,
    _: *const clap_output_events,
) {
    for k in 0..(*i).size.unwrap()(i) {
        take(p, (*i).get.unwrap()(i, k));
    }
}
unsafe extern "C" fn save(p: *const clap_plugin, s: *const clap_ostream) -> bool {
    // The second value says whether the main thread was called, as it was asked to be.
    let all = [
        me(p).db,
        f64::from(u8::from(me(p).called.load(Ordering::SeqCst))),
    ];
    let bytes: Vec<u8> = all.iter().flat_map(|v| v.to_le_bytes()).collect();
    (*s).write.unwrap()(s, bytes.as_ptr().cast(), 16) == 16
}
unsafe extern "C" fn load(p: *const clap_plugin, s: *const clap_istream) -> bool {
    let mut b = [0u8; 16];
    if (*s).read.unwrap()(s, b.as_mut_ptr().cast(), 16) != 16 {
        return false;
    }
    me(p).db = f64::from_le_bytes(b[..8].try_into().unwrap());
    true
}
unsafe extern "C" fn latency(p: *const clap_plugin) -> u32 {
    if me(p).tone {
        0
    } else {
        LOOK_AHEAD as u32
    }
}

unsafe extern "C" fn extension(_: *const clap_plugin, id: *const c_char) -> *const c_void {
    static PORTS: clap_plugin_audio_ports = clap_plugin_audio_ports {
        count: Some(port_count),
        get: Some(port),
    };
    static NOTES: clap_plugin_note_ports = clap_plugin_note_ports {
        count: Some(note_count),
        get: Some(note_port),
    };
    static PARAMS: clap_plugin_params = clap_plugin_params {
        count: Some(param_count),
        get_info: Some(param),
        get_value: Some(value),
        value_to_text: None,
        text_to_value: None,
        flush: Some(flush),
    };
    static STATE: clap_plugin_state = clap_plugin_state {
        save: Some(save),
        load: Some(load),
    };
    static LATENCY: clap_plugin_latency = clap_plugin_latency { get: Some(latency) };
    let id = CStr::from_ptr(id);
    if id == CLAP_EXT_AUDIO_PORTS {
        ptr::from_ref(&PORTS).cast()
    } else if id == CLAP_EXT_NOTE_PORTS {
        ptr::from_ref(&NOTES).cast()
    } else if id == CLAP_EXT_PARAMS {
        ptr::from_ref(&PARAMS).cast()
    } else if id == CLAP_EXT_STATE {
        ptr::from_ref(&STATE).cast()
    } else if id == CLAP_EXT_LATENCY {
        ptr::from_ref(&LATENCY).cast()
    } else {
        ptr::null()
    }
}

unsafe extern "C" fn count(_: *const clap_plugin_factory) -> u32 {
    LIST.len() as u32
}
unsafe extern "C" fn descriptor(
    _: *const clap_plugin_factory,
    i: u32,
) -> *const clap_plugin_descriptor {
    LIST.get(i as usize).map_or(ptr::null(), ptr::from_ref)
}
unsafe extern "C" fn create(
    _: *const clap_plugin_factory,
    host: *const clap_host,
    id: *const c_char,
) -> *const clap_plugin {
    let Some(d) = LIST
        .iter()
        .find(|d| CStr::from_ptr(d.id) == CStr::from_ptr(id))
    else {
        return ptr::null();
    };
    let mut m = Box::new(Me {
        plugin: clap_plugin {
            desc: d,
            plugin_data: ptr::null_mut(),
            init: Some(init),
            destroy: Some(destroy),
            activate: Some(activate),
            deactivate: Some(deactivate),
            start_processing: Some(start),
            stop_processing: Some(stop),
            reset: Some(reset),
            process: Some(process),
            get_extension: Some(extension),
            on_main_thread: Some(on_main),
        },
        host,
        tone: ptr::eq(d, &LIST[1]),
        db: 0.0,
        held: 0,
        called: AtomicBool::new(false),
        on: false,
        going: false,
        late: vec![[0.0; 2]; LOOK_AHEAD],
    });
    m.plugin.plugin_data = ptr::from_mut(&mut *m).cast();
    &Box::leak(m).plugin
}

unsafe extern "C" fn open(_: *const c_char) -> bool {
    true
}
unsafe extern "C" fn close() {}
unsafe extern "C" fn factory(id: *const c_char) -> *const c_void {
    static F: clap_plugin_factory = clap_plugin_factory {
        get_plugin_count: Some(count),
        get_plugin_descriptor: Some(descriptor),
        create_plugin: Some(create),
    };
    if CStr::from_ptr(id) == CLAP_PLUGIN_FACTORY_ID {
        ptr::from_ref(&F).cast()
    } else {
        ptr::null()
    }
}

#[no_mangle]
pub static clap_entry: clap_plugin_entry = clap_plugin_entry {
    clap_version: clap_version {
        major: 1,
        minor: 1,
        revision: 0,
    },
    init: Some(open),
    deinit: Some(close),
    get_factory: Some(factory),
};
