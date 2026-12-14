// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The 64-bit Windows side: load a driver on a worker thread, ask it, let it go.

use super::{clean_name, clsid_from_reg, parse_guid, DriverDetails, PROBE_RATES};
use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

type Hwnd = *mut c_void;

#[repr(C)]
struct Guid {
    d1: u32,
    d2: u16,
    d3: u16,
    d4: [u8; 8],
}

impl Guid {
    fn from_bytes(b: [u8; 16]) -> Self {
        Self {
            d1: u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            d2: u16::from_le_bytes([b[4], b[5]]),
            d3: u16::from_le_bytes([b[6], b[7]]),
            d4: [b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]],
        }
    }
}

#[repr(C)]
struct Msg {
    hwnd: Hwnd,
    message: u32,
    w_param: usize,
    l_param: isize,
    time: u32,
    pt_x: i32,
    pt_y: i32,
}

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(reserved: *mut c_void, coinit: u32) -> i32;
    fn CoUninitialize();
    fn CoCreateInstance(
        clsid: *const Guid,
        outer: *mut c_void,
        context: u32,
        iid: *const Guid,
        out: *mut *mut c_void,
    ) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn CreateWindowExW(
        ex_style: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: Hwnd,
        menu: *mut c_void,
        instance: *mut c_void,
        param: *mut c_void,
    ) -> Hwnd;
    fn DestroyWindow(window: Hwnd) -> i32;
    fn PeekMessageW(msg: *mut Msg, window: Hwnd, min: u32, max: u32, remove: u32) -> i32;
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> isize;
}

/// `ASIOChannelInfo`: the host sets `channel` and `is_input`, the driver fills the rest.
#[repr(C)]
struct ChannelInfo {
    channel: i32,
    is_input: i32,
    is_active: i32,
    group: i32,
    sample_type: i32,
    name: [u8; 32],
}

type Fn0 = unsafe extern "system" fn(*mut Iasio) -> i32;

/// The `IASIO` method table, in the published order. Entries this crate never calls are
/// plain pointers, so they cannot be called by mistake.
#[repr(C)]
struct Vtbl {
    query_interface: *const c_void,
    add_ref: *const c_void,
    release: unsafe extern "system" fn(*mut Iasio) -> u32,
    init: unsafe extern "system" fn(*mut Iasio, Hwnd) -> i32,
    get_driver_name: unsafe extern "system" fn(*mut Iasio, *mut u8),
    get_driver_version: Fn0,
    get_error_message: unsafe extern "system" fn(*mut Iasio, *mut u8),
    start: *const c_void,
    stop: *const c_void,
    get_channels: unsafe extern "system" fn(*mut Iasio, *mut i32, *mut i32) -> i32,
    get_latencies: unsafe extern "system" fn(*mut Iasio, *mut i32, *mut i32) -> i32,
    get_buffer_size:
        unsafe extern "system" fn(*mut Iasio, *mut i32, *mut i32, *mut i32, *mut i32) -> i32,
    can_sample_rate: unsafe extern "system" fn(*mut Iasio, f64) -> i32,
    get_sample_rate: unsafe extern "system" fn(*mut Iasio, *mut f64) -> i32,
    set_sample_rate: unsafe extern "system" fn(*mut Iasio, f64) -> i32,
    get_clock_sources: *const c_void,
    set_clock_source: *const c_void,
    get_sample_position: *const c_void,
    get_channel_info: unsafe extern "system" fn(*mut Iasio, *mut ChannelInfo) -> i32,
    create_buffers: *const c_void,
    dispose_buffers: *const c_void,
    control_panel: Fn0,
    future: *const c_void,
    output_ready: *const c_void,
}

#[repr(C)]
struct Iasio {
    vtbl: *const Vtbl,
}

/// A loaded driver, released when this is dropped (always on the thread that loaded it).
struct Driver(*mut Iasio);

impl Driver {
    fn vt(&self) -> &Vtbl {
        // SAFETY: the pointer came from a successful `CoCreateInstance` and stays valid until the
        // `Drop` below; a COM object's first field is its method table, which lives as long as it.
        unsafe { &*(*self.0).vtbl }
    }
}

impl Drop for Driver {
    fn drop(&mut self) {
        // SAFETY: the one `Release` for the reference `CoCreateInstance` gave us, on the same
        // thread that created it.
        unsafe {
            (self.vt().release)(self.0);
        }
    }
}

/// The hidden message-only window drivers want as their system handle.
struct Window(Hwnd);

impl Window {
    fn new() -> Self {
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        // SAFETY: a plain call with a built-in window class; `-3` is the message-only parent.
        let h = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                std::ptr::null(),
                0,
                0,
                0,
                0,
                0,
                -3isize as Hwnd,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        Window(h)
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: the window was made on this thread and is destroyed once.
            unsafe {
                DestroyWindow(self.0);
            }
        }
    }
}

/// Lets queued window messages through, for drivers that post some while they start.
fn pump() {
    let mut msg = Msg {
        hwnd: std::ptr::null_mut(),
        message: 0,
        w_param: 0,
        l_param: 0,
        time: 0,
        pt_x: 0,
        pt_y: 0,
    };
    for _ in 0..200 {
        // SAFETY: `msg` is a valid, writable message record for the calls that take it.
        unsafe {
            if PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, 1) == 0 {
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// A driver that stopped answering. Nothing else is loaded until the app restarts.
static STALLED: AtomicBool = AtomicBool::new(false);
/// A request (or an open control panel) still holds a driver.
static ACTIVE: AtomicBool = AtomicBool::new(false);

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const COINIT_APARTMENTTHREADED: u32 = 2;
const CLSCTX_INPROC_SERVER: u32 = 1;
/// How long a read of details or a rate change may take.
const ANSWER_WAIT: Duration = Duration::from_secs(10);
/// How long to wait for a control panel call before taking it to be open (a modal panel
/// does not return until it is closed).
const PANEL_WAIT: Duration = Duration::from_secs(3);

fn guid_of(driver: &str) -> Result<[u8; 16], String> {
    if driver.is_empty()
        || driver
            .chars()
            .any(|c| c.is_control() || c == '"' || c == '\\')
    {
        return Err("That is not an ASIO driver name.".into());
    }
    let out = std::process::Command::new("reg")
        .args([
            "query",
            &format!(r"HKLM\SOFTWARE\ASIO\{driver}"),
            "/v",
            "CLSID",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Could not read the driver list: {e}"))?;
    if !out.status.success() {
        return Err(format!("\"{driver}\" is not an installed ASIO driver."));
    }
    clsid_from_reg(&String::from_utf8_lossy(&out.stdout))
        .and_then(|t| parse_guid(&t))
        .ok_or_else(|| format!("The registry entry for \"{driver}\" has no usable driver id."))
}

/// Loads the driver, runs `work` on it and lets it go. Runs on its own thread.
fn session<T>(
    guid: [u8; 16],
    work: impl FnOnce(&Driver) -> Result<T, String>,
) -> Result<T, String> {
    // SAFETY: starts this thread's apartment; ended below only when it started.
    let started = unsafe { CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED) } >= 0;
    let result = (|| {
        let window = Window::new();
        let clsid = Guid::from_bytes(guid);
        let mut object: *mut c_void = std::ptr::null_mut();
        // SAFETY: drivers answer to their own class id as the interface id; `object` is
        // written only on success.
        let hr = unsafe {
            CoCreateInstance(
                &clsid,
                std::ptr::null_mut(),
                CLSCTX_INPROC_SERVER,
                &clsid,
                &mut object,
            )
        };
        if hr < 0 || object.is_null() {
            return Err(format!(
                "Windows could not load the driver (code {:#010x}). Another program may be using it.",
                hr as u32
            ));
        }
        let driver = Driver(object.cast());
        // SAFETY: `init` takes the window handle and answers 1 for success.
        let ok = unsafe { (driver.vt().init)(driver.0, window.0) };
        pump();
        if ok == 0 {
            let mut text = [0u8; 124];
            // SAFETY: the driver writes at most 124 bytes, as the interface says.
            unsafe { (driver.vt().get_error_message)(driver.0, text.as_mut_ptr()) };
            let why = clean_name(&text);
            return Err(if why.is_empty() {
                "The driver would not start. Is the interface plugged in?".into()
            } else {
                format!("The driver would not start: {why}")
            });
        }
        work(&driver)
    })();
    if started {
        // SAFETY: pairs with the successful `CoInitializeEx` above.
        unsafe { CoUninitialize() };
    }
    result
}

/// Runs `work` on a worker thread and waits `wait` for it. On a timeout, `on_timeout` (when given)
/// is the answer; otherwise the driver is marked stalled and left alone.
fn run<T: Send + 'static>(
    driver: &str,
    wait: Duration,
    on_timeout: Option<T>,
    work: impl FnOnce(&Driver) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    if STALLED.load(Ordering::SeqCst) {
        return Err("A driver stopped answering earlier. Restart the app before reading driver details again.".into());
    }
    let guid = guid_of(driver)?;
    if ACTIVE.swap(true, Ordering::SeqCst) {
        return Err("A driver request is still running, or the driver's own panel is open. Close it and try again.".into());
    }
    let (tx, rx) = mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("asio-driver".into())
        .spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| session(guid, work)))
                .unwrap_or_else(|_| Err("The driver failed while it was being read.".to_string()));
            ACTIVE.store(false, Ordering::SeqCst);
            let _ = tx.send(r);
        });
    if let Err(e) = spawned {
        ACTIVE.store(false, Ordering::SeqCst);
        return Err(format!("Could not start the driver helper: {e}"));
    }
    match rx.recv_timeout(wait) {
        Ok(r) => r,
        Err(mpsc::RecvTimeoutError::Timeout) => match on_timeout {
            Some(v) => Ok(v),
            None => {
                STALLED.store(true, Ordering::SeqCst);
                Err("The driver did not answer in time. Nothing was changed. Restart the app before trying it again.".into())
            }
        },
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            Err("The driver helper ended without an answer.".into())
        }
    }
}

fn channel_names(d: &Driver, count: i32, input: bool) -> Vec<String> {
    (0..count.clamp(0, 256))
        .map(|c| {
            let mut info = ChannelInfo {
                channel: c,
                is_input: i32::from(input),
                is_active: 0,
                group: 0,
                sample_type: -1,
                name: [0; 32],
            };
            // SAFETY: `info` is a valid record the driver fills in.
            let rc = unsafe { (d.vt().get_channel_info)(d.0, &mut info) };
            let name = if rc == 0 {
                clean_name(&info.name)
            } else {
                String::new()
            };
            if name.is_empty() {
                format!("Channel {}", c + 1)
            } else {
                name
            }
        })
        .collect()
}

fn gather(d: &Driver) -> Result<DriverDetails, String> {
    let mut name = [0u8; 32];
    // SAFETY (this block and the ones after it): each call passes records that live through the
    // call, of the sizes the interface documents.
    unsafe { (d.vt().get_driver_name)(d.0, name.as_mut_ptr()) };
    let version = unsafe { (d.vt().get_driver_version)(d.0) };
    let (mut ins, mut outs) = (0i32, 0i32);
    let rc = unsafe { (d.vt().get_channels)(d.0, &mut ins, &mut outs) };
    if rc != 0 {
        return Err("The driver could not say how many channels it has.".into());
    }
    let inputs = channel_names(d, ins, true);
    let outputs = channel_names(d, outs, false);
    let (mut lo, mut hi, mut pref, mut gran) = (0i32, 0i32, 0i32, 0i32);
    let buffer = (unsafe { (d.vt().get_buffer_size)(d.0, &mut lo, &mut hi, &mut pref, &mut gran) }
        == 0)
        .then_some((lo, hi, pref));
    let (mut li, mut lout) = (0i32, 0i32);
    let latency =
        (unsafe { (d.vt().get_latencies)(d.0, &mut li, &mut lout) } == 0).then_some((li, lout));
    let mut now = 0f64;
    let rate = (unsafe { (d.vt().get_sample_rate)(d.0, &mut now) } == 0 && now >= 1.0)
        .then(|| now.round() as u32);
    let mut rates: Vec<u32> = PROBE_RATES
        .iter()
        .copied()
        .filter(|&r| unsafe { (d.vt().can_sample_rate)(d.0, f64::from(r)) } == 0)
        .collect();
    rates.sort_unstable();
    Ok(DriverDetails {
        name: clean_name(&name),
        version,
        inputs,
        outputs,
        rates,
        rate,
        buffer,
        latency,
    })
}

/// What the driver reports: channel names, rates, buffer range and latency.
/// Fails when the driver is busy (playback or a recording holds it) or will not start.
pub fn details(driver: &str) -> Result<DriverDetails, String> {
    run(driver, ANSWER_WAIT, None, gather)
}

/// Asks the driver to run at `rate`. Returns the rate it reports afterwards.
pub fn set_sample_rate(driver: &str, rate: u32) -> Result<u32, String> {
    run(driver, ANSWER_WAIT, None, move |d| {
        // SAFETY: plain calls with a rate by value and a record that lives through the call.
        if unsafe { (d.vt().can_sample_rate)(d.0, f64::from(rate)) } != 0 {
            return Err(format!("The driver does not offer {rate} Hz."));
        }
        let rc = unsafe { (d.vt().set_sample_rate)(d.0, f64::from(rate)) };
        if rc != 0 {
            return Err(format!("The driver refused {rate} Hz (code {rc})."));
        }
        let mut now = 0f64;
        let got = unsafe { (d.vt().get_sample_rate)(d.0, &mut now) };
        Ok(if got == 0 && now >= 1.0 {
            now.round() as u32
        } else {
            rate
        })
    })
}

/// Opens the driver's own settings window. Some panels stay open until closed, so this
/// returns after a short wait either way; the driver stays held until the panel is closed.
pub fn open_control_panel(driver: &str) -> Result<(), String> {
    run(driver, PANEL_WAIT, Some(()), |d| {
        // SAFETY: a plain call on the loaded driver.
        let rc = unsafe { (d.vt().control_panel)(d.0) };
        pump();
        if rc == 0 || rc == 0x3f48_47a0 {
            Ok(())
        } else {
            Err("This driver has no control panel to open.".into())
        }
    })
}
