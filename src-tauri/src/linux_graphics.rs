// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Linux: how the window is drawn. WebKitGTK's default is to switch the graphics card on only when a
//! page seems to need it, which can leave the waveform and spectrum drawn on the processor and
//! flickering while they scroll. The editor asks for the graphics card to be used from the start.
//!
//! To go back to the system's own choice, start the editor with `ALTERED_SOFTWARE_DRAWING=1`.
//! WebKitGTK's own switches (`WEBKIT_DISABLE_DMABUF_RENDERER=1`, `WEBKIT_DISABLE_COMPOSITING_MODE=1`)
//! still work and take over when set.

use webkit2gtk::{HardwareAccelerationPolicy, SettingsExt, WebView, WebViewExt};

/// The policy for the given environment: the system's own choice when the person asked for it,
/// otherwise always use the graphics card.
pub fn policy(software_drawing: Option<&str>) -> HardwareAccelerationPolicy {
    match software_drawing {
        Some(v) if !v.is_empty() && v != "0" => HardwareAccelerationPolicy::OnDemand,
        _ => HardwareAccelerationPolicy::Always,
    }
}

/// Asks the window's WebKitGTK view to draw on the graphics card.
pub fn apply(view: &WebView) {
    let Some(settings) = WebViewExt::settings(view) else {
        return;
    };
    settings.set_hardware_acceleration_policy(policy(
        std::env::var("ALTERED_SOFTWARE_DRAWING").ok().as_deref(),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphics_card_unless_asked_otherwise() {
        assert_eq!(policy(None), HardwareAccelerationPolicy::Always);
        assert_eq!(policy(Some("")), HardwareAccelerationPolicy::Always);
        assert_eq!(policy(Some("0")), HardwareAccelerationPolicy::Always);
        assert_eq!(policy(Some("1")), HardwareAccelerationPolicy::OnDemand);
    }
}
