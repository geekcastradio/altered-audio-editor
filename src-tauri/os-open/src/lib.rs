// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Files opened from Finder. A Mac does not put them among the words a program is started with: it
//! sends the running program an event, at the start and at any time after. `listen` hears that
//! event. On Windows and Linux it does nothing.

use std::path::PathBuf;

/// Calls `opened` with the files each time the system asks for some to be opened. Call it once, on
/// the main thread, before the window's event loop starts: the first event comes while the loop
/// is starting up.
pub fn listen(opened: impl Fn(Vec<PathBuf>) + Send + Sync + 'static) {
    #[cfg(target_os = "macos")]
    mac::listen(Box::new(opened));
    #[cfg(not(target_os = "macos"))]
    drop(opened);
}

#[cfg(target_os = "macos")]
mod mac {
    use std::path::PathBuf;
    use std::ptr::NonNull;
    use std::sync::OnceLock;

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject};
    use objc2::{class, define_class, msg_send, sel, AnyThread};

    #[link(name = "Foundation", kind = "framework")]
    extern "C" {}

    type Opened = Box<dyn Fn(Vec<PathBuf>) + Send + Sync>;
    static OPENED: OnceLock<Opened> = OnceLock::new();

    /// The system names its events and their parts with four letters.
    const fn four(s: &[u8; 4]) -> u32 {
        u32::from_be_bytes(*s)
    }
    const CORE: u32 = four(b"aevt");
    const OPEN: u32 = four(b"odoc");
    const DIRECT: u32 = four(b"----");

    define_class!(
        // SAFETY: NSObject has no rules for its subclasses, and this one has no Drop.
        #[unsafe(super(NSObject))]
        #[name = "AlteredAudioOpenDocuments"]
        struct Listener;

        impl Listener {
            #[unsafe(method(open:reply:))]
            fn open(&self, event: &AnyObject, _reply: &AnyObject) {
                let files = files_in(event);
                if let (Some(f), false) = (OPENED.get(), files.is_empty()) {
                    f(files);
                }
            }
        }
    );

    impl Listener {
        fn new() -> Retained<Self> {
            // SAFETY: `init` of NSObject takes nothing and returns the object.
            unsafe { msg_send![Self::alloc(), init] }
        }
    }

    /// The files an event names. `event` is an NSAppleEventDescriptor.
    fn files_in(event: &AnyObject) -> Vec<PathBuf> {
        // SAFETY: each message is one its receiver has, with the types its header gives. The text
        // is copied before the string that holds it can go away.
        unsafe {
            let list: Option<Retained<AnyObject>> =
                msg_send![event, paramDescriptorForKeyword: DIRECT];
            let Some(list) = list else {
                return Vec::new();
            };
            let n: isize = msg_send![&*list, numberOfItems];
            let one = |d: &AnyObject| -> Option<PathBuf> {
                // Asks for the item as a file address, whatever kind of reference it came as.
                let url: Option<Retained<AnyObject>> = msg_send![d, fileURLValue];
                let path: Option<Retained<AnyObject>> = msg_send![&*url?, path];
                let path = path?;
                let text: *const std::ffi::c_char = msg_send![&*path, UTF8String];
                (!text.is_null()).then(|| {
                    PathBuf::from(
                        std::ffi::CStr::from_ptr(text)
                            .to_string_lossy()
                            .into_owned(),
                    )
                })
            };
            if n == 0 {
                // A single file may come without a list around it.
                return one(&list).into_iter().collect();
            }
            (1..=n)
                .filter_map(|i| {
                    let d: Option<Retained<AnyObject>> = msg_send![&*list, descriptorAtIndex: i];
                    one(&*d?)
                })
                .collect()
        }
    }

    fn text(s: &std::ffi::CStr) -> Retained<AnyObject> {
        // SAFETY: the text is valid UTF-8 ended by zero, and is copied.
        unsafe { msg_send![class!(NSString), stringWithUTF8String: s.as_ptr()] }
    }

    pub fn listen(opened: Opened) {
        if OPENED.set(opened).is_err() {
            return;
        }
        // The system's own handler is put in as the program starts up, so ours goes in just after,
        // which is still before the first event is handed out.
        let ready = RcBlock::new(|_: NonNull<AnyObject>| {
            let listener = Listener::new();
            // SAFETY: the listener has the method named, and the manager is told of it for this
            // one event. The manager does not keep it alive, so it is never let go.
            unsafe {
                let manager: Retained<AnyObject> =
                    msg_send![class!(NSAppleEventManager), sharedAppleEventManager];
                let _: () = msg_send![&*manager,
                    setEventHandler: &*listener,
                    andSelector: sel!(open:reply:),
                    forEventClass: CORE,
                    andEventID: OPEN];
            }
            std::mem::forget(listener);
        });
        let name = text(c"NSApplicationWillFinishLaunchingNotification");
        // SAFETY: the names and types are those of the header; the block is copied by the center,
        // and runs on the main thread, where the note is posted.
        unsafe {
            let center: Retained<AnyObject> =
                msg_send![class!(NSNotificationCenter), defaultCenter];
            let kept: Retained<AnyObject> = msg_send![&*center,
                addObserverForName: &*name,
                object: Option::<&AnyObject>::None,
                queue: Option::<&AnyObject>::None,
                usingBlock: &*ready];
            std::mem::forget(kept);
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_files_of_an_event_are_read_in_order() {
            // An event as Finder makes it: a list of file addresses as its direct part.
            // SAFETY: as in `files_in`.
            unsafe {
                let descriptor = class!(NSAppleEventDescriptor);
                let list: Retained<AnyObject> = msg_send![descriptor, listDescriptor];
                for (i, p) in [c"/tmp/One two.wav", c"/tmp/Caf\u{e9}.altaudio"]
                    .iter()
                    .enumerate()
                {
                    let url: Retained<AnyObject> =
                        msg_send![class!(NSURL), fileURLWithPath: &*text(p)];
                    let d: Retained<AnyObject> =
                        msg_send![descriptor, descriptorWithFileURL: &*url];
                    let _: () = msg_send![&*list, insertDescriptor: &*d, atIndex: i as isize + 1];
                }
                let event: Retained<AnyObject> = msg_send![descriptor, recordDescriptor];
                let _: () = msg_send![&*event, setParamDescriptor: &*list, forKeyword: DIRECT];
                let got = files_in(&event);
                assert_eq!(got.len(), 2);
                assert!(got[0].ends_with("One two.wav"));
                assert!(got[1].extension().is_some_and(|e| e == "altaudio"));
            }
        }
    }
}
