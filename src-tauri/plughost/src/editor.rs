// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The plug-in's own window. The host process opens a plain top-level
//! window and lets the plug-in draw into it, so a plug-in window that
//! hangs never freezes the editor. Windows only for now; elsewhere the
//! plug-in's controls show in the editor's own effect window.

#[cfg(not(windows))]
use std::sync::{Arc, Mutex};

#[cfg(not(windows))]
use crate::com::Edit;
#[cfg(not(windows))]
use vst3::ComPtr;
#[cfg(not(windows))]
use vst3::Steinberg::Vst::IEditController;

pub trait EditorWindow {
    /// Handles window messages; false once the user has closed it.
    fn pump(&mut self) -> bool;
    /// The plug-in asked for a new size.
    fn resize(&mut self, w: i32, h: i32);
    fn raise(&mut self);
}

#[cfg(not(windows))]
pub fn open(
    _controller: &ComPtr<IEditController>,
    _title: &str,
    _edits: Arc<Mutex<Vec<Edit>>>,
    _owner: u64,
) -> Result<Box<dyn EditorWindow>, String> {
    Err(
        "Plug-in windows open on Windows for now. The plug-in's controls are in its effect window."
            .into(),
    )
}

/// A CLAP plug-in's window.
#[cfg(not(windows))]
pub fn open_clap(
    _plugin: &crate::clap::Plugin,
    _title: &str,
    _owner: u64,
) -> Result<Box<dyn EditorWindow>, String> {
    Err(
        "Plug-in windows open on Windows for now. The plug-in's controls are in its effect window."
            .into(),
    )
}

#[cfg(windows)]
pub use win::{open, open_clap};

#[cfg(windows)]
mod win {
    use std::cell::Cell;
    use std::ffi::c_void;
    use std::ptr;
    use std::sync::{Arc, Mutex};

    use clap_sys::ext::gui::{
        clap_plugin_gui, clap_window, clap_window_handle, CLAP_WINDOW_API_WIN32,
    };
    use clap_sys::plugin::clap_plugin;
    use vst3::Steinberg::Vst::{IEditController, IEditControllerTrait, ViewType};
    use vst3::Steinberg::{
        kPlatformTypeHWND, kResultTrue, IPlugFrame, IPlugView, IPlugViewTrait, ViewRect,
    };
    use vst3::{ComPtr, ComWrapper};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
        GetClientRect, LoadCursorW, PeekMessageW, RegisterClassW, SetForegroundWindow,
        SetWindowPos, ShowWindow, TranslateMessage, CW_USEDEFAULT, IDC_ARROW, MSG, PM_REMOVE,
        SWP_NOMOVE, SWP_NOZORDER, SW_SHOW, WM_CLOSE, WM_SIZE, WNDCLASSW, WS_CAPTION,
        WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_THICKFRAME,
    };

    use super::EditorWindow;
    use crate::com::{Edit, Frame};

    thread_local! {
        static CLOSED: Cell<bool> = const { Cell::new(false) };
        static SIZED: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// The plug-in window's message handler.
    ///
    /// # Safety
    /// Only Windows calls this, with a window of our class and that
    /// message's own parameters.
    unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_CLOSE => {
                CLOSED.with(|c| c.set(true));
                0
            }
            WM_SIZE => {
                let mut r = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                // SAFETY: hwnd is the live window this message is for, and
                // GetClientRect writes into the RECT on our stack.
                unsafe { GetClientRect(hwnd, &mut r) };
                SIZED.with(|s| s.set(Some((r.right - r.left, r.bottom - r.top))));
                0
            }
            // SAFETY: passes Windows' own arguments straight back, as every
            // window procedure must for messages it does not handle.
            _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
        }
    }

    /// What a plug-in draws into its window with, whichever kind it is.
    trait View {
        fn size(&self) -> (i32, i32);
        fn can_resize(&self) -> bool;
        /// Puts it in the window. False when it would not.
        fn attach(&mut self, hwnd: HWND) -> bool;
        fn sized(&mut self, w: i32, h: i32);
        /// Takes it out again, before the window goes.
        fn detach(&mut self);
    }

    struct Vst3View {
        view: ComPtr<IPlugView>,
        frame: ComWrapper<Frame>,
        /// It is in a window, and has to be taken out.
        inside: bool,
    }

    impl View for Vst3View {
        fn size(&self) -> (i32, i32) {
            // SAFETY: ViewRect is plain C data, so zeroed is valid, and the live view only writes
            // into the one on this stack.
            let r = unsafe {
                let mut r: ViewRect = std::mem::zeroed();
                self.view.getSize(&mut r);
                r
            };
            (r.right - r.left, r.bottom - r.top)
        }

        fn can_resize(&self) -> bool {
            // SAFETY: a live view (owned by self) on the main thread.
            unsafe { self.view.canResize() == kResultTrue }
        }

        fn attach(&mut self, hwnd: HWND) -> bool {
            // SAFETY: as above. The frame is kept as long as the view, and hwnd is our live window.
            unsafe {
                if let Some(f) = self.frame.as_com_ref::<IPlugFrame>() {
                    self.view.setFrame(f.as_ptr());
                }
                self.inside =
                    self.view.attached(hwnd as *mut c_void, kPlatformTypeHWND) == kResultTrue;
            }
            self.inside
        }

        fn sized(&mut self, w: i32, h: i32) {
            let mut r = ViewRect {
                left: 0,
                top: 0,
                right: w,
                bottom: h,
            };
            // SAFETY: a live view, and a ViewRect on this stack.
            unsafe {
                self.view.onSize(&mut r);
            }
        }

        fn detach(&mut self) {
            // SAFETY: as VST3 asks: no frame, then out of the window, before the window goes.
            unsafe {
                self.view.setFrame(ptr::null_mut());
                if std::mem::take(&mut self.inside) {
                    self.view.removed();
                }
            }
        }
    }

    struct ClapView {
        plugin: *const clap_plugin,
        gui: clap_plugin_gui,
    }

    impl View for ClapView {
        fn size(&self) -> (i32, i32) {
            let (mut w, mut h) = (0u32, 0u32);
            // SAFETY: the plug-in outlives its window (see `Loaded`), its gui was created, and this
            // is the main thread. The sizes are written into this stack.
            unsafe {
                if let Some(f) = self.gui.get_size {
                    f(self.plugin, &mut w, &mut h);
                }
            }
            (w as i32, h as i32)
        }

        fn can_resize(&self) -> bool {
            // SAFETY: as above.
            unsafe { self.gui.can_resize.is_some_and(|f| f(self.plugin)) }
        }

        fn attach(&mut self, hwnd: HWND) -> bool {
            let window = clap_window {
                api: CLAP_WINDOW_API_WIN32.as_ptr(),
                specific: clap_window_handle {
                    win32: hwnd as *mut c_void,
                },
            };
            // SAFETY: as above, with our live window. The struct outlives the call.
            unsafe {
                let into = self.gui.set_parent.is_some_and(|f| f(self.plugin, &window));
                if into {
                    if let Some(f) = self.gui.show {
                        f(self.plugin);
                    }
                }
                into
            }
        }

        fn sized(&mut self, w: i32, h: i32) {
            let (mut w, mut h) = (w.max(1) as u32, h.max(1) as u32);
            // SAFETY: as above.
            unsafe {
                if let Some(f) = self.gui.adjust_size {
                    f(self.plugin, &mut w, &mut h);
                }
                if let Some(f) = self.gui.set_size {
                    f(self.plugin, w, h);
                }
            }
        }

        fn detach(&mut self) {
            // SAFETY: as above. Destroyed once, before the window it is in.
            unsafe {
                if let Some(f) = self.gui.hide {
                    f(self.plugin);
                }
                if let Some(f) = self.gui.destroy {
                    f(self.plugin);
                }
            }
        }
    }

    struct Win {
        hwnd: HWND,
        view: Box<dyn View>,
        style: u32,
        resizable: bool,
    }

    /// Opens a CLAP plug-in's window.
    pub fn open_clap(
        plugin: &crate::clap::Plugin,
        title: &str,
        owner: u64,
    ) -> Result<Box<dyn EditorWindow>, String> {
        let (plugin, gui) = plugin
            .gui()
            .ok_or("This plug-in has no window of its own.")?;
        let api = CLAP_WINDOW_API_WIN32.as_ptr();
        // SAFETY: on the main thread, with a live plug-in whose gui is not open yet (the host keeps
        // one window per plug-in).
        unsafe {
            if !gui.is_api_supported.is_some_and(|f| f(plugin, api, false)) {
                return Err("This plug-in's window does not support Windows.".into());
            }
            if !gui.create.is_some_and(|f| f(plugin, api, false)) {
                return Err("The plug-in could not open its window.".into());
            }
        }
        open_view(Box::new(ClapView { plugin, gui }), title, owner)
    }

    pub fn open(
        controller: &ComPtr<IEditController>,
        title: &str,
        edits: Arc<Mutex<Vec<Edit>>>,
        owner: u64,
    ) -> Result<Box<dyn EditorWindow>, String> {
        // SAFETY: on the host's main thread, as VST3 requires for views. The controller is alive
        // (borrowed from the Plugin), and the view from createView is taken over by ComPtr (null
        // gives None).
        let view = unsafe {
            let view = ComPtr::<IPlugView>::from_raw(controller.createView(ViewType::kEditor))
                .ok_or("This plug-in has no window of its own.")?;
            if view.isPlatformTypeSupported(kPlatformTypeHWND) != kResultTrue {
                return Err("This plug-in's window does not support Windows.".into());
            }
            view
        };
        let frame = ComWrapper::new(Frame { edits });
        open_view(
            Box::new(Vst3View {
                view,
                frame,
                inside: false,
            }),
            title,
            owner,
        )
    }

    fn open_view(
        mut view: Box<dyn View>,
        title: &str,
        owner: u64,
    ) -> Result<Box<dyn EditorWindow>, String> {
        // SAFETY: every Win32 call gets either null where documented as allowed or pointers to
        // locals and wide strings that outlive the call (`class` and `name` live to the end of this
        // block). The window handle is checked before use and destroyed on every error path after
        // it was made.
        unsafe {
            let hinst = GetModuleHandleW(ptr::null());
            let class = wide("AlteredAudioPluginWindow");
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(proc_),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: ptr::null_mut(),
                hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
                hbrBackground: ptr::null_mut(),
                lpszMenuName: ptr::null(),
                lpszClassName: class.as_ptr(),
            };
            // Fails harmlessly when the class is already registered.
            RegisterClassW(&wc);
            let resizable = view.can_resize();
            let mut style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
            if resizable {
                style |= WS_THICKFRAME;
            }
            let (w, h) = view.size();
            let (w, h) = (w.max(100), h.max(60));
            let mut r = RECT {
                left: 0,
                top: 0,
                right: w,
                bottom: h,
            };
            AdjustWindowRectEx(&mut r, style, 0, 0);
            let name = wide(title);
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                name.as_ptr(),
                style,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                r.right - r.left,
                r.bottom - r.top,
                // Owned by the editor's main window: it stays above it, and
                // clicking in the main window never buries it.
                if owner == 0 {
                    ptr::null_mut()
                } else {
                    owner as usize as _
                },
                ptr::null_mut(),
                hinst,
                ptr::null(),
            );
            if hwnd.is_null() {
                view.detach();
                return Err("Could not open a window for the plug-in.".into());
            }
            if !view.attach(hwnd) {
                view.detach();
                DestroyWindow(hwnd);
                return Err("The plug-in could not open its window.".into());
            }
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
            CLOSED.with(|c| c.set(false));
            Ok(Box::new(Win {
                hwnd,
                view,
                style,
                resizable,
            }))
        }
    }

    impl EditorWindow for Win {
        fn pump(&mut self) -> bool {
            // SAFETY: the standard message loop on the thread that made the
            // window; MSG is plain C data, so zeroed is valid, and a null
            // window handle asks for every window on this thread.
            unsafe {
                let mut msg: MSG = std::mem::zeroed();
                while PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            if let (true, Some((w, h))) = (self.resizable, SIZED.with(|s| s.take())) {
                self.view.sized(w, h);
            }
            !CLOSED.with(|c| c.get())
        }

        fn resize(&mut self, w: i32, h: i32) {
            // SAFETY: self.hwnd is our live window (destroyed only in Drop);
            // AdjustWindowRectEx writes into the RECT on our stack, and a null
            // insert-after handle is allowed with SWP_NOZORDER.
            unsafe {
                let mut r = RECT {
                    left: 0,
                    top: 0,
                    right: w,
                    bottom: h,
                };
                AdjustWindowRectEx(&mut r, self.style, 0, 0);
                SetWindowPos(
                    self.hwnd,
                    ptr::null_mut(),
                    0,
                    0,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOMOVE | SWP_NOZORDER,
                );
            }
        }

        fn raise(&mut self) {
            // SAFETY: self.hwnd is our live window (destroyed only in Drop).
            unsafe {
                ShowWindow(self.hwnd, SW_SHOW);
                SetForegroundWindow(self.hwnd);
            }
        }
    }

    impl Drop for Win {
        fn drop(&mut self) {
            // The plug-in leaves its window before the window goes away.
            self.view.detach();
            // SAFETY: our own window, destroyed exactly once, here.
            unsafe {
                DestroyWindow(self.hwnd);
            }
        }
    }
}
