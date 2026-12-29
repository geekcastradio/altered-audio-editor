// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The design tokens of `src/styles/tokens.css` (dark theme), and the interface font. Values are
//! copied, not invented: when a token changes in the web interface it changes here.

use egui::{Color32, FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

const fn hex(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

pub const SURFACE_0: Color32 = hex(0x1f1f23);
pub const SURFACE_1: Color32 = hex(0x29292e);
pub const SURFACE_2: Color32 = hex(0x313137);
pub const SURFACE_3: Color32 = hex(0x3b3b42);
pub const BORDER: Color32 = hex(0x46464e);
pub const BORDER_STRONG: Color32 = hex(0x585861);
pub const TEXT: Color32 = hex(0xdedee2);
pub const TEXT_DIM: Color32 = hex(0xa6a6ae);
pub const TEXT_FAINT: Color32 = hex(0x6c6c74);
pub const ACCENT: Color32 = hex(0x3fa9f5);
pub const ACCENT_DIM: Color32 = hex(0x2a6f9f);
pub const PLAYHEAD: Color32 = hex(0xf2c14e);
pub const VALUE: Color32 = hex(0x5cb8ff);
pub const GUTTER: Color32 = hex(0x151518);
/// The title bar of a box, and the words on it.
pub const TITLE_BAR: Color32 = hex(0xc6c7ce);
pub const TITLE_INK: Color32 = hex(0x1a1a1e);
pub const DANGER: Color32 = hex(0xe5534b);

/// 13 px, the interface's standard size.
pub const FONT_SIZE: f32 = 13.0;
pub const FONT_SIZE_SMALL: f32 = 12.0;

/// Where the web page's `--font-mono` faces are: Cascadia Mono, then Consolas, then what other
/// systems use.
const NUMBER_FONTS: [&str; 6] = [
    "C:\\Windows\\Fonts\\CascadiaMono.ttf",
    "C:\\Windows\\Fonts\\consola.ttf",
    "/System/Library/Fonts/Menlo.ttc",
    "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
    "/usr/share/fonts/dejavu-sans-mono-fonts/DejaVuSansMono.ttf",
];

/// The family for semibold text.
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

/// How heavy text is, to match the web page's. egui makes light letters on dark bolder on its own,
/// which is too much. The browser on Linux and macOS draws them as they are; on Windows it draws
/// light letters on dark heavier: bright words by a fifth, dim ones less (measured on two pairs of
/// screenshots, 2026-12-28 and 2026-12-29).
pub fn text_weight(ctx: &egui::Context, dark: bool) {
    use egui::epaint::FontColorTransferFunction as Weight;
    let weight = match cfg!(windows) && dark {
        true => Weight::Gamma(0.65),
        false => Weight::Off,
    };
    if ctx
        .global_style()
        .visuals
        .text_options
        .color_transfer_function
        != weight
    {
        ctx.all_styles_mut(|s| s.visuals.text_options.color_transfer_function = weight);
    }
}

/// Installs Source Sans 3 (SIL Open Font License) as the interface font.
pub fn install_fonts(ctx: &egui::Context) {
    text_weight(ctx, true);
    let mut fonts = FontDefinitions::empty();
    fonts.font_data.insert(
        "source-sans-3".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../fonts/SourceSans3-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "source-sans-3-semibold".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../fonts/SourceSans3-Semibold.ttf"
        ))),
    );
    fonts
        .families
        .insert(FontFamily::Proportional, vec!["source-sans-3".into()]);
    fonts
        .families
        .insert(FontFamily::Monospace, vec!["source-sans-3-semibold".into()]);
    // The numbers' font is the system's own, the one the web page asks for by name. Nothing is
    // shipped for it: without one, the semibold face stands in.
    if let Some(data) = NUMBER_FONTS.iter().find_map(|p| std::fs::read(p).ok()) {
        fonts
            .font_data
            .insert("numbers".into(), Arc::new(FontData::from_owned(data)));
        fonts.families.insert(
            FontFamily::Monospace,
            vec!["numbers".into(), "source-sans-3-semibold".into()],
        );
    }
    fonts
        .families
        .insert(semibold(), vec!["source-sans-3-semibold".into()]);
    ctx.set_fonts(fonts);
}
