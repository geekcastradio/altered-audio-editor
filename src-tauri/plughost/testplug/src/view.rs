// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The test plug-in's window: a plain red box that checks what a real one needs from its host. It
//! is given a place to go, asks for a bigger size once its timer has come round five times, and
//! then writes what it saw to the file named in `ALTERED_TEST_VIEW`. Not on Windows, where the
//! host's windows are checked by hand.

use std::cell::{Cell, RefCell};

use super::*;

const PLATFORM: FIDString = if cfg!(target_os = "macos") {
    kPlatformTypeNSView
} else {
    kPlatformTypeX11EmbedWindowID
};

pub fn make() -> *mut IPlugView {
    if cfg!(windows) || std::env::var_os("ALTERED_TEST_VIEW").is_none() {
        return ptr::null_mut();
    }
    let v = ComWrapper::new(View::default());
    let me = v.to_com_ptr::<IPlugView>().unwrap();
    v.me.set(me.as_ptr());
    me.into_raw()
}

#[derive(Default)]
struct View {
    /// Itself, as the host knows it.
    me: Cell<*mut IPlugView>,
    frame: Cell<*mut IPlugFrame>,
    ticks: Cell<u32>,
    sized: Cell<(i32, i32)>,
    inside: RefCell<Option<sys::Inside>>,
}

impl View {
    /// The timer came round. True when it has seen enough.
    unsafe fn tick(&self) -> bool {
        self.ticks.set(self.ticks.get() + 1);
        if self.ticks.get() == 5 {
            let mut r = ViewRect {
                left: 0,
                top: 0,
                right: 420,
                bottom: 260,
            };
            if let Some(f) = ComRef::from_raw(self.frame.get()) {
                f.resizeView(self.me.get(), &mut r);
            }
        }
        if self.ticks.get() < 15 {
            return false;
        }
        let (parent, heard) = self
            .inside
            .borrow()
            .as_ref()
            .map_or(((0, 0), 0), |i| i.seen());
        let (w, h) = self.sized.get();
        let said = format!(
            "parent {}x{} sized {w}x{h} heard {heard}",
            parent.0, parent.1
        );
        std::fs::write(std::env::var_os("ALTERED_TEST_VIEW").unwrap(), said).unwrap();
        true
    }
}

impl Class for View {
    type Interfaces = (IPlugView,);
}

impl IPlugViewTrait for View {
    unsafe fn isPlatformTypeSupported(&self, kind: FIDString) -> tresult {
        let same = std::ffi::CStr::from_ptr(kind) == std::ffi::CStr::from_ptr(PLATFORM);
        if same {
            kResultTrue
        } else {
            kResultFalse
        }
    }
    unsafe fn attached(&self, parent: *mut c_void, _kind: FIDString) -> tresult {
        *self.inside.borrow_mut() = Some(sys::Inside::new(parent, self));
        kResultTrue
    }
    unsafe fn removed(&self) -> tresult {
        if let Some(i) = self.inside.borrow_mut().take() {
            i.leave(self);
        }
        kResultTrue
    }
    unsafe fn onWheel(&self, _distance: f32) -> tresult {
        kResultFalse
    }
    unsafe fn onKeyDown(&self, _key: char16, _code: int16, _mods: int16) -> tresult {
        kResultFalse
    }
    unsafe fn onKeyUp(&self, _key: char16, _code: int16, _mods: int16) -> tresult {
        kResultFalse
    }
    unsafe fn getSize(&self, size: *mut ViewRect) -> tresult {
        *size = ViewRect {
            left: 0,
            top: 0,
            right: 300,
            bottom: 200,
        };
        kResultTrue
    }
    unsafe fn onSize(&self, size: *mut ViewRect) -> tresult {
        self.sized.set(((*size).right, (*size).bottom));
        kResultTrue
    }
    unsafe fn onFocus(&self, _on: TBool) -> tresult {
        kResultTrue
    }
    unsafe fn setFrame(&self, frame: *mut IPlugFrame) -> tresult {
        self.frame.set(frame);
        kResultTrue
    }
    unsafe fn canResize(&self) -> tresult {
        kResultFalse
    }
    unsafe fn checkSizeConstraint(&self, _r: *mut ViewRect) -> tresult {
        kResultTrue
    }
}

#[cfg(target_os = "linux")]
mod sys {
    use super::*;
    use std::os::fd::AsRawFd;
    use vst3::Steinberg::Linux::IRunLoopTrait;
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::*;
    use x11rb::rust_connection::RustConnection;

    /// What the host calls. The view outlives it: it is taken out in `leave`.
    struct Called(*const View);

    impl Class for Called {
        type Interfaces = (Linux::ITimerHandler, Linux::IEventHandler);
    }
    impl Linux::ITimerHandlerTrait for Called {
        unsafe fn onTimer(&self) {
            (*self.0).tick();
        }
    }
    impl Linux::IEventHandlerTrait for Called {
        unsafe fn onFDIsSet(&self, _fd: i32) {
            if let Some(i) = (*self.0).inside.borrow().as_ref() {
                while let Ok(Some(_)) = i.x.poll_for_event() {
                    i.heard.set(i.heard.get() + 1);
                }
            }
        }
    }

    pub struct Inside {
        x: RustConnection,
        parent: Window,
        window: Window,
        heard: Cell<u32>,
        called: ComWrapper<Called>,
        /// Kept, since the host takes its frame back before the view is taken out.
        all: ComPtr<Linux::IRunLoop>,
    }

    unsafe fn turns(view: &View) -> ComPtr<Linux::IRunLoop> {
        let frame = ComRef::from_raw(view.frame.get()).unwrap();
        frame.cast().expect("the frame gives turns")
    }

    impl Inside {
        pub unsafe fn new(parent: *mut c_void, view: &View) -> Self {
            let (x, _) = x11rb::connect(None).unwrap();
            let parent = parent as usize as Window;
            let window = x.generate_id().unwrap();
            let look = CreateWindowAux::new()
                .background_pixel(0x00c0_3030)
                .event_mask(EventMask::EXPOSURE | EventMask::STRUCTURE_NOTIFY);
            let kind = WindowClass::INPUT_OUTPUT;
            x.create_window(0, window, parent, 0, 0, 300, 200, 0, kind, 0, &look)
                .unwrap();
            x.flush().unwrap();
            let called = ComWrapper::new(Called(view));
            let all = turns(view);
            all.registerTimer(called.as_com_ref().unwrap().as_ptr(), 20);
            let fd = x.stream().as_raw_fd();
            all.registerEventHandler(called.as_com_ref().unwrap().as_ptr(), fd);
            Self {
                x,
                parent,
                window,
                heard: Cell::new(0),
                called,
                all,
            }
        }
        pub fn seen(&self) -> ((i32, i32), u32) {
            let g = self.x.get_geometry(self.parent).unwrap().reply().unwrap();
            ((i32::from(g.width), i32::from(g.height)), self.heard.get())
        }
        pub unsafe fn leave(&self, _view: &View) {
            let all = &self.all;
            all.unregisterTimer(self.called.as_com_ref().unwrap().as_ptr());
            all.unregisterEventHandler(self.called.as_com_ref().unwrap().as_ptr());
            let _ = self.x.destroy_window(self.window);
            let _ = self.x.flush();
        }
    }
}

#[cfg(target_os = "macos")]
mod sys {
    use super::*;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject};
    use objc2::{class, define_class, msg_send, sel, AnyThread};
    use objc2_foundation::{NSPoint, NSRect, NSSize};

    std::thread_local! {
        static VIEW: Cell<*const View> = const { Cell::new(ptr::null()) };
    }

    define_class!(
        // SAFETY: NSObject has no rules for its subclasses, and this one has no Drop.
        #[unsafe(super(NSObject))]
        #[name = "AlteredTestTicker"]
        struct Ticker;

        impl Ticker {
            #[unsafe(method(tick:))]
            fn tick(&self, _timer: &AnyObject) {
                let v = VIEW.with(Cell::get);
                if !v.is_null() {
                    unsafe { (*v).tick() };
                }
            }
        }
    );

    pub struct Inside {
        parent: Retained<AnyObject>,
        own: Retained<AnyObject>,
        timer: Retained<AnyObject>,
    }

    impl Inside {
        pub unsafe fn new(parent: *mut c_void, view: &View) -> Self {
            VIEW.with(|v| v.set(view));
            let parent = Retained::retain(parent.cast::<AnyObject>()).unwrap();
            let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(300.0, 200.0));
            let own: Retained<AnyObject> =
                msg_send![msg_send![class!(NSView), alloc], initWithFrame: frame];
            let _: () = msg_send![&*parent, addSubview: &*own];
            let ticker: Retained<Ticker> = msg_send![Ticker::alloc(), init];
            let timer: Retained<AnyObject> = msg_send![class!(NSTimer),
                scheduledTimerWithTimeInterval: 0.02f64,
                target: &*ticker,
                selector: sel!(tick:),
                userInfo: Option::<&AnyObject>::None,
                repeats: true];
            Self { parent, own, timer }
        }
        pub fn seen(&self) -> ((i32, i32), u32) {
            // SAFETY: live views on the main thread.
            unsafe {
                let b: NSRect = msg_send![&*self.parent, bounds];
                let window: Option<Retained<AnyObject>> = msg_send![&*self.own, window];
                let shown: bool = window.is_some_and(|w| msg_send![&*w, isVisible]);
                (
                    (b.size.width as i32, b.size.height as i32),
                    u32::from(shown),
                )
            }
        }
        pub unsafe fn leave(&self, _view: &View) {
            VIEW.with(|v| v.set(ptr::null()));
            let _: () = msg_send![&*self.timer, invalidate];
            let _: () = msg_send![&*self.own, removeFromSuperview];
        }
    }
}

#[cfg(windows)]
mod sys {
    use super::*;
    pub struct Inside;
    impl Inside {
        pub unsafe fn new(_: *mut c_void, _: &View) -> Self {
            Self
        }
        pub fn seen(&self) -> ((i32, i32), u32) {
            ((0, 0), 0)
        }
        pub unsafe fn leave(&self, _: &View) {}
    }
}
