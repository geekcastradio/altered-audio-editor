// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A plug-in's window on a Mac. The host has no window of its own otherwise, so the first plug-in
//! window makes this process one that can have them, without a Dock icon.

use std::cell::Cell;
use std::ffi::CStr;

use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::{AnyObject, NSObject};
use objc2::{class, define_class, msg_send, AnyThread};
use objc2_foundation::{NSPoint, NSRect, NSSize};

use crate::editor::{EditorWindow, Parent, View};

#[link(name = "AppKit", kind = "framework")]
extern "C" {
    static NSDefaultRunLoopMode: &'static AnyObject;
}

const TITLED: usize = 1;
const CLOSABLE: usize = 2;
const MINIATURIZABLE: usize = 4;
const RESIZABLE: usize = 8;
/// An app with windows and no Dock icon.
const ACCESSORY: isize = 1;

thread_local! {
    static CLOSED: Cell<bool> = const { Cell::new(false) };
    static READY: Cell<bool> = const { Cell::new(false) };
}

define_class!(
    // SAFETY: NSObject has no rules for its subclasses, and this one has no Drop.
    #[unsafe(super(NSObject))]
    #[name = "AlteredAudioPluginWindowDelegate"]
    struct Closer;

    impl Closer {
        /// The window is closed by the host, after the plug-in has left it.
        #[unsafe(method(windowShouldClose:))]
        fn should_close(&self, _window: &AnyObject) -> bool {
            CLOSED.with(|c| c.set(true));
            false
        }
    }
);

struct Win {
    window: Retained<AnyObject>,
    _closer: Retained<Closer>,
    view: Box<dyn View>,
    resizable: bool,
    size: (i32, i32),
}

fn app() -> Retained<AnyObject> {
    // SAFETY: makes or gives the one application object, on the main thread.
    unsafe { msg_send![class!(NSApplication), sharedApplication] }
}

/// The size of what is inside the window.
fn inside(window: &AnyObject) -> (i32, i32) {
    // SAFETY: a live window on the main thread; both messages are NSView's and NSWindow's own.
    let b: NSRect = unsafe {
        let content: Retained<AnyObject> = msg_send![window, contentView];
        msg_send![&*content, bounds]
    };
    (b.size.width.round() as i32, b.size.height.round() as i32)
}

pub(crate) fn open_view(
    mut view: Box<dyn View>,
    title: &str,
    _owner: u64,
) -> Result<Box<dyn EditorWindow>, String> {
    let (w, h) = view.size();
    let size = (w.max(100), h.max(60));
    let resizable = view.can_resize();
    let title = std::ffi::CString::new(title.replace('\0', "")).unwrap_or_default();
    autoreleasepool(|_| {
        let app = app();
        // SAFETY: on the host's main thread. Every message is one its receiver has, with the types
        // its header gives; the window is kept by `Win` and is told not to let go of itself.
        let (window, closer, parent) = unsafe {
            if !READY.with(|r| r.replace(true)) {
                let _: bool = msg_send![&*app, setActivationPolicy: ACCESSORY];
                let _: () = msg_send![&*app, finishLaunching];
            }
            let frame = NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(f64::from(size.0), f64::from(size.1)),
            );
            let mut style = TITLED | CLOSABLE | MINIATURIZABLE;
            if resizable {
                style |= RESIZABLE;
            }
            let window: Option<Retained<AnyObject>> = msg_send![
                msg_send![class!(NSWindow), alloc],
                initWithContentRect: frame,
                styleMask: style,
                backing: 2usize,
                defer: false];
            let window = window.ok_or("Could not open a window for the plug-in.")?;
            let _: () = msg_send![&*window, setReleasedWhenClosed: false];
            let name: Retained<AnyObject> = {
                let t: &CStr = &title;
                msg_send![class!(NSString), stringWithUTF8String: t.as_ptr()]
            };
            let _: () = msg_send![&*window, setTitle: &*name];
            let closer: Retained<Closer> = msg_send![Closer::alloc(), init];
            let _: () = msg_send![&*window, setDelegate: &*closer];
            let _: () = msg_send![&*window, center];
            let content: Retained<AnyObject> = msg_send![&*window, contentView];
            let parent = Retained::as_ptr(&content).cast_mut().cast();
            (window, closer, parent)
        };
        if !view.attach(parent) {
            view.detach();
            // SAFETY: our own window, which nothing is in.
            unsafe {
                let _: () = msg_send![&*window, setDelegate: Option::<&AnyObject>::None];
                let _: () = msg_send![&*window, close];
            }
            return Err("The plug-in could not open its window.".to_string());
        }
        CLOSED.with(|c| c.set(false));
        let mut win = Win {
            window,
            _closer: closer,
            view,
            resizable,
            size,
        };
        win.raise();
        Ok(Box::new(win) as Box<dyn EditorWindow>)
    })
}

impl EditorWindow for Win {
    fn pump(&mut self) -> bool {
        autoreleasepool(|_| {
            let app = app();
            // SAFETY: the usual event loop of an application, on the main thread. No date means it
            // does not wait. This also runs the timers of the plug-in.
            unsafe {
                loop {
                    let e: Option<Retained<AnyObject>> = msg_send![&*app,
                        nextEventMatchingMask: usize::MAX,
                        untilDate: Option::<&AnyObject>::None,
                        inMode: NSDefaultRunLoopMode,
                        dequeue: true];
                    let Some(e) = e else { break };
                    let _: () = msg_send![&*app, sendEvent: &*e];
                }
                let _: () = msg_send![&*app, updateWindows];
            }
        });
        let now = inside(&self.window);
        if now != self.size {
            self.size = now;
            if self.resizable {
                self.view.sized(now.0, now.1);
            }
        }
        !CLOSED.with(|c| c.get())
    }

    fn resize(&mut self, w: i32, h: i32) {
        self.size = (w, h);
        // SAFETY: our own live window on the main thread. The top left corner stays where it is.
        unsafe {
            let old: NSRect = msg_send![&*self.window, frame];
            let size = NSSize::new(f64::from(w), f64::from(h));
            let _: () = msg_send![&*self.window, setContentSize: size];
            let new: NSRect = msg_send![&*self.window, frame];
            let top = old.origin.y + old.size.height - new.size.height;
            let at = NSPoint::new(old.origin.x, top);
            let _: () = msg_send![&*self.window, setFrameOrigin: at];
        }
    }

    fn raise(&mut self) {
        // SAFETY: as above.
        unsafe {
            let _: () = msg_send![&*app(), activateIgnoringOtherApps: true];
            let nobody: Option<&AnyObject> = None;
            let _: () = msg_send![&*self.window, makeKeyAndOrderFront: nobody];
        }
    }
}

impl Drop for Win {
    fn drop(&mut self) {
        // The plug-in leaves its window before the window goes away.
        self.view.detach();
        autoreleasepool(|_| {
            // SAFETY: our own window, closed once, here.
            unsafe {
                let _: () = msg_send![&*self.window, setDelegate: Option::<&AnyObject>::None];
                let _: () = msg_send![&*self.window, close];
            }
        });
    }
}
