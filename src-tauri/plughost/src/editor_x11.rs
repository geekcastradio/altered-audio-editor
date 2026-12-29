// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A plug-in's window on Linux: a plain X11 window (plug-ins there draw into X11, also under
//! Wayland, which runs X11 programs). The plug-in puts its own window inside ours, by the XEmbed
//! rules.

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConfigureWindowAux, ConnectionExt, CreateWindowAux, EventMask,
    InputFocus, PropMode, StackMode, Window, WindowClass,
};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::editor::{EditorWindow, Parent, View};

x11rb::atom_manager! {
    Names: NamesCookie {
        WM_PROTOCOLS,
        WM_DELETE_WINDOW,
        _NET_WM_NAME,
        _NET_ACTIVE_WINDOW,
        UTF8_STRING,
        _XEMBED,
    }
}

const EMBEDDED: u32 = 0;
const ACTIVATE: u32 = 1;
const FOCUS_IN: u32 = 4;

struct Win {
    x: RustConnection,
    root: Window,
    window: Window,
    names: Names,
    view: Box<dyn View>,
    resizable: bool,
    size: (u16, u16),
    /// The plug-in's own window, once it is inside.
    child: Option<Window>,
}

type Failed = Box<dyn std::error::Error>;

pub(crate) fn open_view(
    view: Box<dyn View>,
    title: &str,
    owner: u64,
) -> Result<Box<dyn EditorWindow>, String> {
    let made = make(view, title, owner);
    let mut win = made.map_err(|e| format!("Could not open a window for the plug-in ({e})."))?;
    let parent = win.window as usize as Parent;
    if !win.view.attach(parent) {
        // Dropping it takes the plug-in out and the window away.
        return Err("The plug-in could not open its window.".into());
    }
    let _ = win.x.flush();
    Ok(Box::new(win))
}

fn make(view: Box<dyn View>, title: &str, owner: u64) -> Result<Win, Failed> {
    let (x, screen) = x11rb::connect(None)?;
    let screen = &x.setup().roots[screen];
    let (root, black) = (screen.root, screen.black_pixel);
    let names = Names::new(&x)?.reply()?;
    let window = x.generate_id()?;
    let (w, h) = view.size();
    let size = (w.clamp(100, 8_000) as u16, h.clamp(60, 8_000) as u16);
    let hear =
        EventMask::STRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_NOTIFY | EventMask::FOCUS_CHANGE;
    x.create_window(
        x11rb::COPY_DEPTH_FROM_PARENT,
        window,
        root,
        0,
        0,
        size.0,
        size.1,
        0,
        WindowClass::INPUT_OUTPUT,
        x11rb::COPY_FROM_PARENT,
        &CreateWindowAux::new()
            .background_pixel(black)
            .event_mask(hear),
    )?;
    let text = title.as_bytes();
    x.change_property8(
        PropMode::REPLACE,
        window,
        AtomEnum::WM_NAME,
        AtomEnum::STRING,
        text,
    )?;
    x.change_property8(
        PropMode::REPLACE,
        window,
        names._NET_WM_NAME,
        names.UTF8_STRING,
        text,
    )?;
    x.change_property8(
        PropMode::REPLACE,
        window,
        AtomEnum::WM_CLASS,
        AtomEnum::STRING,
        b"altered-audio-plugin\0Altered Audio Editor\0",
    )?;
    x.change_property32(
        PropMode::REPLACE,
        window,
        names.WM_PROTOCOLS,
        AtomEnum::ATOM,
        &[names.WM_DELETE_WINDOW],
    )?;
    if owner != 0 {
        // It stays above the editor's window and goes with it when that is minimized.
        x.change_property32(
            PropMode::REPLACE,
            window,
            AtomEnum::WM_TRANSIENT_FOR,
            AtomEnum::WINDOW,
            &[owner as u32],
        )?;
    }
    let win = Win {
        resizable: view.can_resize(),
        x,
        root,
        window,
        names,
        view,
        size,
        child: None,
    };
    win.hints(size)?;
    // On the screen before the plug-in goes in: some wait to be shown until their parent is.
    win.x.map_window(window)?;
    win.x.sync()?;
    Ok(win)
}

impl Win {
    /// Tells the window manager how big it may be: only this size when the plug-in cannot change.
    fn hints(&self, size: (u16, u16)) -> Result<(), Failed> {
        let mut h = x11rb::properties::WmSizeHints::new();
        if !self.resizable {
            let s = (i32::from(size.0), i32::from(size.1));
            h.min_size = Some(s);
            h.max_size = Some(s);
        }
        h.set_normal_hints(&self.x, self.window)?;
        Ok(())
    }

    /// Says something to the plug-in's window, by the XEmbed rules.
    fn tell(&self, child: Window, what: u32, data: u32) {
        let words = [x11rb::CURRENT_TIME, what, 0, data, 0];
        let e = ClientMessageEvent::new(32, child, self.names._XEMBED, words);
        let _ = self.x.send_event(false, child, EventMask::NO_EVENT, e);
    }

    fn came_in(&mut self, child: Window) {
        if self.child == Some(child) {
            return;
        }
        self.child = Some(child);
        // One that is there already is not hurt by being shown again.
        let _ = self.x.map_window(child);
        self.tell(child, EMBEDDED, self.window);
        self.tell(child, ACTIVATE, 0);
        self.tell(child, FOCUS_IN, 0);
    }

    /// False when it was closed.
    fn hear(&mut self, e: &Event) -> bool {
        match e {
            Event::ClientMessage(m)
                if m.window == self.window
                    && m.type_ == self.names.WM_PROTOCOLS
                    && m.data.as_data32()[0] == self.names.WM_DELETE_WINDOW =>
            {
                return false;
            }
            Event::DestroyNotify(d) if d.window == self.window => return false,
            Event::DestroyNotify(d) if Some(d.window) == self.child => self.child = None,
            Event::CreateNotify(c) if c.parent == self.window => self.came_in(c.window),
            Event::ReparentNotify(r) if r.parent == self.window && r.window != self.window => {
                self.came_in(r.window);
            }
            Event::ReparentNotify(r) if Some(r.window) == self.child => self.child = None,
            Event::ConfigureNotify(c) if c.window == self.window => {
                let now = (c.width, c.height);
                if now != self.size {
                    self.size = now;
                    if self.resizable {
                        self.view.sized(i32::from(now.0), i32::from(now.1));
                    }
                }
            }
            Event::FocusIn(f) if f.event == self.window => {
                if let Some(c) = self.child {
                    let _ = self
                        .x
                        .set_input_focus(InputFocus::PARENT, c, x11rb::CURRENT_TIME);
                    self.tell(c, FOCUS_IN, 0);
                }
            }
            _ => {}
        }
        true
    }
}

impl EditorWindow for Win {
    fn pump(&mut self) -> bool {
        loop {
            match self.x.poll_for_event() {
                Ok(Some(e)) => {
                    if !self.hear(&e) {
                        return false;
                    }
                }
                Ok(None) => break,
                // The display is gone, and the window with it.
                Err(_) => return false,
            }
        }
        let _ = self.x.flush();
        true
    }

    fn resize(&mut self, w: i32, h: i32) {
        let size = (w.clamp(1, 8_000) as u16, h.clamp(1, 8_000) as u16);
        // The plug-in asked for it, so it is not told of it again.
        self.size = size;
        let _ = self.hints(size);
        let to = ConfigureWindowAux::new()
            .width(u32::from(size.0))
            .height(u32::from(size.1));
        let _ = self.x.configure_window(self.window, &to);
        let _ = self.x.flush();
    }

    fn raise(&mut self) {
        let _ = self.x.map_window(self.window);
        let up = ConfigureWindowAux::new().stack_mode(StackMode::ABOVE);
        let _ = self.x.configure_window(self.window, &up);
        // Asked of the window manager too, which is who decides where there is one.
        let words = [1, x11rb::CURRENT_TIME, 0, 0, 0];
        let e = ClientMessageEvent::new(32, self.window, self.names._NET_ACTIVE_WINDOW, words);
        let to = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        let _ = self.x.send_event(false, self.root, to, e);
        let _ = self.x.flush();
    }
}

impl Drop for Win {
    fn drop(&mut self) {
        // The plug-in leaves its window before the window goes away.
        self.view.detach();
        let _ = self.x.destroy_window(self.window);
        let _ = self.x.sync();
    }
}
