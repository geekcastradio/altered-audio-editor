// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The child web view: a transparent strip over the top of the window, standing in for the
//! menus and panels that stay in HTML. Windows only in this spike.

use winit::event_loop::EventLoopProxy;
use winit::window::Window;
use wry::dpi::{LogicalPosition, LogicalSize};
use wry::{Rect, WebView, WebViewBuilder};

use crate::{UserEvent, STRIP};

const PAGE: &str = r#"<!doctype html><html><head><meta charset="utf-8"><style>
html,body{margin:0;height:100%;background:transparent;font:13px Segoe UI,sans-serif;color:#e8eef2}
#bar{display:flex;gap:8px;align-items:center;height:100%;padding:0 10px;box-sizing:border-box;
background:rgba(20,26,32,.55)}
button{background:#2b3a46;color:#e8eef2;border:1px solid #46606f;border-radius:4px;padding:6px 10px}
button:hover{background:#38505f}
input{background:rgba(0,0,0,.4);color:#e8eef2;border:1px solid #46606f;border-radius:4px;padding:5px 8px;width:160px}
#stats{margin-left:auto;font-variant-numeric:tabular-nums;opacity:.9}
</style></head><body><div id="bar">
<button onclick="m('play')">Play / Stop</button>
<button onclick="m('zoom-in')">Zoom in</button>
<button onclick="m('zoom-out')">Zoom out</button>
<button onclick="m('zoom-full')">Zoom full</button>
<input id="t" placeholder="type here to test keys" oninput="m('typed:'+this.value)">
<span id="stats">waiting</span></div>
<script>function m(s){window.ipc.postMessage(s)}
function stats(s){document.getElementById('stats').textContent=s}</script>
</body></html>"#;

pub struct Shell {
    view: WebView,
}

fn bounds(window: &Window) -> Rect {
    let scale = window.scale_factor();
    let size = window.inner_size().to_logical::<f64>(scale);
    Rect {
        position: LogicalPosition::new(0.0, 0.0).into(),
        size: LogicalSize::new(size.width, STRIP).into(),
    }
}

impl Shell {
    pub fn new(window: &Window, proxy: EventLoopProxy<UserEvent>) -> Result<Self, String> {
        let view = WebViewBuilder::new()
            .with_bounds(bounds(window))
            .with_transparent(true)
            .with_html(PAGE)
            .with_ipc_handler(move |req| {
                let _ = proxy.send_event(UserEvent::Page(req.body().to_string()));
            })
            .build_as_child(window)
            .map_err(|e| e.to_string())?;
        Ok(Self { view })
    }

    pub fn resize(&self, window: &Window) {
        let _ = self.view.set_bounds(bounds(window));
    }

    pub fn show_stats(&self, line: &str) {
        let safe = line.replace('\\', "").replace('\'', "");
        let _ = self.view.evaluate_script(&format!("stats('{safe}')"));
    }
}
