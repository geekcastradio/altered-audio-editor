// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The light and classic themes, and Sync with System. Everything is drawn in the dark theme's
//! colours; for another theme the finished picture's colours are changed for that theme's before
//! they reach the screen. The colours are the web page's own (`src/styles/tokens.css`). Greys go
//! from one scale to the other; clips, waveforms and other colours that carry meaning stay.

use egui::epaint::{ColorMode, Shape, Stroke};
use egui::{Color32, Context, LayerId, Painter, Rect};
use std::cell::{Cell, RefCell};

/// What was chosen (View > Theme, the tool strip, Settings > Appearance).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Choice {
    Light,
    System,
    #[default]
    Dark,
    Classic,
}

impl Choice {
    pub fn from_saved(v: &str) -> Self {
        match v {
            "light" => Self::Light,
            "system" => Self::System,
            "classic" => Self::Classic,
            _ => Self::Dark,
        }
    }

    pub fn saved(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::System => "system",
            Self::Dark => "dark",
            Self::Classic => "classic",
        }
    }

    /// Which of the tool strip's three boxes is lit.
    pub(crate) fn place(self) -> Option<usize> {
        [Self::Light, Self::System, Self::Dark]
            .iter()
            .position(|c| *c == self)
    }

    fn skin(self, system_light: bool) -> Option<&'static Skin> {
        match self {
            Self::Light => Some(&LIGHT),
            Self::System => system_light.then_some(&LIGHT),
            Self::Dark => None,
            Self::Classic => Some(&CLASSIC),
        }
    }
}

struct Skin {
    /// Colours with a colour of their own in this theme.
    named: &'static [(u32, u32)],
    /// The dark theme's greys and what each becomes, darkest first; others lie between.
    greys: &'static [(u8, u8)],
    /// Pale colours are made deeper, to stand out on light panels.
    deepen: bool,
}

static LIGHT: Skin = Skin {
    named: &[
        (0x1f1f23, 0xe9e9ed),
        (0x29292e, 0xdfdfe4),
        (0x313137, 0xd3d3d9),
        (0x3b3b42, 0xc6c6ce),
        (0x46464e, 0xb0b0ba),
        (0x585861, 0x8f8f9b),
        (0xdedee2, 0x1d1d22),
        (0xa6a6ae, 0x3a3a43),
        (0x6c6c74, 0x62626c),
        (0x3fa9f5, 0x135c98),
        (0x2a6f9f, 0x2d5f8f),
        (0xf2c14e, 0xb57b00),
        (0x5cb8ff, 0x053f75),
        (0x151518, 0xbcbcc5),
        (0xe5534b, 0xc8372f),
        (0xc6c7ce, 0x2d2f38),
        (0x1a1a1e, 0xf1f1f4),
        (0x232328, 0xd0d0d8),
        (0x2b2b31, 0xc6c6ce),
        (0x3d3d46, 0xb9b9c6),
        (0x141417, 0x8f8f9b),
        (0x303036, 0xc0c0c9),
        (0x37373e, 0xb8b8c2),
        // A picked tab (`PICKED`).
        (0x7a7a83, 0x55555f),
        // The scroll bars, as the browser has them in its light scheme.
        (0x2c2c2c, 0xfcfcfc),
        (0x9f9f9f, 0x8b8b8b),
        (0xd1d1d1, 0x636363),
        // The lit tool and button.
        (0x2c3f51, 0xb4c8da),
    ],
    greys: &[
        (0, 0xff),
        (0x20, 0xe6),
        (0x2a, 0xdc),
        (0x32, 0xd0),
        (0x3c, 0xc4),
        (0x48, 0xae),
        (0x5a, 0x90),
        (0x6e, 0x62),
        (0xa8, 0x3a),
        (0xe0, 0x1d),
        (0xff, 0x10),
    ],
    deepen: true,
};

static CLASSIC: Skin = Skin {
    named: &[
        (0x1f1f23, 0x141416),
        (0x29292e, 0x1b1b1e),
        (0x313137, 0x232327),
        (0x3b3b42, 0x2c2c31),
        (0x46464e, 0x34343a),
        (0x585861, 0x44444b),
        (0x151518, 0x0e0e10),
        (0x232328, 0x1b1b1e),
        (0x2b2b31, 0x232328),
        (0x3d3d46, 0x34343b),
        (0x141417, 0x0b0b0d),
        (0x303036, 0x242429),
        (0x37373e, 0x2b2b31),
        (0xdedee2, 0xd6d6da),
        (0xa6a6ae, 0x9a9aa2),
    ],
    greys: &[
        (0, 0),
        (0x15, 0x0e),
        (0x3b, 0x2c),
        (0x58, 0x44),
        (0x6c, 0x6c),
        (0xff, 0xff),
    ],
    deepen: false,
};

/// The fill of a picked tab in the light theme, which has one of its own: a dark one.
pub const PICKED: Color32 = Color32::from_rgb(0x7a, 0x7a, 0x83);
/// Words that are white on such a dark box in the light theme.
pub const ON_DARK: Color32 = Color32::from_rgb(0x11, 0x11, 0x11);

/// The fill and the words of a number that can be dragged or typed.
pub fn number_box() -> (Color32, Color32) {
    match is_light() {
        true => (Color32::from_black_alpha(158), ON_DARK),
        false => (Color32::from_black_alpha(89), crate::theme::ACCENT),
    }
}

/// Whether this is the fill of a lit button: the accent, or a dimmer one.
fn lights(c: Color32) -> bool {
    c.a() == 255 && c.b() > c.r().saturating_add(50) && c.b() > c.g().saturating_add(20)
}

/// How far from grey a colour is before it keeps itself, and by when it does altogether.
const GREY: f32 = 14.0;
const COLOUR: f32 = 60.0;
/// The mean a pale colour comes down to.
const PALE: f32 = 118.0;

impl Skin {
    fn grey(&self, v: f32) -> f32 {
        let at = |w: &[(u8, u8)]| {
            let ((a, x), (b, y)) = (w[0], w[1]);
            let share = (v - f32::from(a)) / (f32::from(b) - f32::from(a));
            f32::from(x) + (f32::from(y) - f32::from(x)) * share
        };
        self.greys
            .windows(2)
            .find(|w| v <= f32::from(w[1].0))
            .map_or(v, at)
    }

    fn change(&self, c: Color32) -> Color32 {
        let [r, g, b, a] = c.to_srgba_unmultiplied();
        // Shadows and the shade behind a dialog stay dark.
        if a == 0 || (a < 255 && r | g | b == 0) {
            return c;
        }
        let key = u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b);
        // A see-through colour comes back a step off after it was multiplied.
        let near = |k: u32| {
            let d = |s: u32| ((k >> s & 0xff) as i32 - (key >> s & 0xff) as i32).abs();
            let room = if a == 255 { 0 } else { 2 };
            d(16) <= room && d(8) <= room && d(0) <= room
        };
        if let Some((_, to)) = self.named.iter().find(|n| near(n.0)) {
            return Color32::from_rgba_unmultiplied(
                (to >> 16) as u8,
                (to >> 8) as u8,
                *to as u8,
                a,
            );
        }
        let rgb = [f32::from(r), f32::from(g), f32::from(b)];
        let most = rgb.iter().copied().fold(0.0, f32::max);
        let least = rgb.iter().copied().fold(255.0, f32::min);
        let keep = ((most - least - GREY) / (COLOUR - GREY)).clamp(0.0, 1.0);
        let mean = (rgb[0] + rgb[1] + rgb[2]) / 3.0;
        let deep = match self.deepen {
            true => (PALE / mean.max(1.0)).min(1.0),
            false => 1.0,
        };
        let to = self.grey(mean);
        let one = |v: f32| {
            let changed = to + (v - mean);
            (changed + (v * deep - changed) * keep)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        Color32::from_rgba_unmultiplied(one(rgb[0]), one(rgb[1]), one(rgb[2]), a)
    }

    fn stroke(&self, s: &mut Stroke) {
        s.color = self.change(s.color);
    }

    /// `lit` are the lit buttons drawn so far: words on one are light in every theme.
    fn shape(&self, s: &mut Shape, lit: &mut Vec<Rect>) {
        match s {
            Shape::Noop | Shape::Callback(_) => {}
            Shape::Vec(all) => all.iter_mut().for_each(|s| self.shape(s, lit)),
            Shape::Circle(c) => {
                c.fill = self.change(c.fill);
                self.stroke(&mut c.stroke);
            }
            Shape::Ellipse(c) => {
                c.fill = self.change(c.fill);
                self.stroke(&mut c.stroke);
            }
            Shape::LineSegment { stroke, .. } => self.stroke(stroke),
            Shape::Path(p) => {
                p.fill = self.change(p.fill);
                if let ColorMode::Solid(c) = &mut p.stroke.color {
                    *c = self.change(*c);
                }
            }
            // A picture keeps its colours.
            Shape::Rect(b) if b.brush.is_none() => {
                if lights(b.fill) && b.rect.height() < 40.0 {
                    lit.push(b.rect);
                } else if b.fill.a() == 255 {
                    // What is drawn over a button is what words lie on from then on.
                    lit.retain(|r| !b.rect.contains_rect(*r));
                }
                b.fill = self.change(b.fill);
                self.stroke(&mut b.stroke);
            }
            Shape::Text(t) => {
                let own = t.galley.job.sections.first().map(|s| s.format.color);
                let c = t
                    .override_text_color
                    .or(own.filter(|c| *c != Color32::PLACEHOLDER))
                    .unwrap_or(t.fallback_color);
                // Dark words are on something bright, which is dark or strong here.
                let at = t.pos + t.galley.size() / 2.0;
                let on_lit = self.deepen
                    && (c.r().max(c.g()).max(c.b()) < 0x50 || lit.iter().any(|r| r.contains(at)));
                t.override_text_color = Some(if on_lit {
                    Color32::from_rgb(0xf6, 0xf6, 0xf8)
                } else {
                    self.change(c)
                });
            }
            Shape::Mesh(m) if m.texture_id == egui::TextureId::default() => {
                for v in &mut std::sync::Arc::make_mut(m).vertices {
                    v.color = self.change(v.color);
                }
            }
            _ => {}
        }
    }
}

thread_local! {
    /// The theme this picture will be put in, for what picks its own colours.
    static NOW: Cell<Option<&'static Skin>> = const { Cell::new(None) };
    /// Which shapes already have their last colours, first to one past the last, in order.
    static OWN: RefCell<Vec<(usize, usize)>> = const { RefCell::new(Vec::new()) };
}

/// Before anything of a picture is drawn.
pub fn begin(choice: Choice, system_light: bool) {
    NOW.set(choice.skin(system_light));
    OWN.with_borrow_mut(Vec::clear);
}

/// Whether this picture is for light panels.
pub fn is_light() -> bool {
    NOW.get().is_some_and(|s| s.deepen)
}

/// What a dark theme colour looks like in this picture, for use inside `as_drawn`.
pub fn shown(c: Color32) -> Color32 {
    NOW.get().map_or(c, |s| s.change(c))
}

/// `share` of a colour over one of the theme's own, for use inside `as_drawn`.
pub fn tint(under: Color32, colour: Color32, share: f32) -> Color32 {
    let under = shown(under);
    let m = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * share).round() as u8;
    Color32::from_rgb(
        m(under.r(), colour.r()),
        m(under.g(), colour.g()),
        m(under.b(), colour.b()),
    )
}

/// What `draw` draws keeps the colours it is given: clips and the tracks' colours look the same
/// on light lanes and on dark ones.
pub fn as_drawn(p: &Painter, draw: impl FnOnce()) {
    if NOW.get().is_none() || p.layer_id() != LayerId::background() {
        return draw();
    }
    let next = || {
        p.ctx()
            .graphics_mut(|g| g.entry(LayerId::background()).next_idx().0)
    };
    let from = next();
    draw();
    let to = next();
    OWN.with_borrow_mut(|o| o.push((from, to)));
}

/// Puts what was drawn in the chosen theme.
pub fn finish(ctx: &Context, choice: Choice, system_light: bool) {
    let Some(skin) = choice.skin(system_light) else {
        return;
    };
    ctx.graphics_mut(|g| {
        let list = g.entry(LayerId::background());
        let mut lit = Vec::new();
        let own = OWN.take();
        let mut own = own.iter().peekable();
        for i in 0..list.next_idx().0 {
            while own.next_if(|o| o.1 <= i).is_some() {}
            if own.peek().is_some_and(|o| o.0 <= i) {
                continue;
            }
            list.mutate_shape(egui::layers::ShapeIdx(i), |s| {
                skin.shape(&mut s.shape, &mut lit)
            });
        }
    });
}

/// The menu row of each choice.
const ROWS: [(&str, Choice); 3] = [
    ("Light Mode", Choice::Light),
    ("Sync with System", Choice::System),
    ("Dark Mode", Choice::Dark),
];

#[cfg(all(feature = "media", not(test)))]
impl crate::shell::View {
    pub(crate) fn load_theme(&mut self, app: Option<&serde_json::Value>) {
        if let Some(t) = app.and_then(|a| a["theme"].as_str()) {
            self.theme = Choice::from_saved(t);
        }
    }

    /// Runs View > Theme. False when `path` is something else.
    pub(crate) fn theme_command(&mut self, path: &str) -> bool {
        let row = path.strip_prefix("View > Theme > ");
        let Some((_, c)) = row.and_then(|r| ROWS.iter().find(|x| x.0 == r)) else {
            return false;
        };
        self.pick_theme(*c);
        true
    }

    pub(crate) fn pick_theme(&mut self, c: Choice) {
        self.theme = c;
        self.save_preference("app.settings", |v| v["theme"] = c.saved().into());
    }
}

/// The check mark of View > Theme's rows. None for any other row.
pub(crate) fn mark(label: &str, now: Choice) -> Option<bool> {
    ROWS.iter().find(|x| x.0 == label).map(|x| x.1 == now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greys_turn_round_and_colours_stay() {
        let light = |r, g, b| LIGHT.change(Color32::from_rgb(r, g, b));
        assert_eq!(light(0x29, 0x29, 0x2e), Color32::from_rgb(0xdf, 0xdf, 0xe4));
        assert_eq!(light(0x3d, 0x8f, 0x6a), Color32::from_rgb(0x3d, 0x8f, 0x6a));
        assert!(light(0x24, 0x24, 0x28).r() > 200 && light(0xf0, 0xf0, 0xf0).r() < 40);
        assert_eq!(LIGHT.change(Color32::TRANSPARENT), Color32::TRANSPARENT);
        assert_eq!(Choice::from_saved("system").saved(), "system");
        assert!(Choice::Dark.skin(true).is_none() && Choice::System.skin(true).is_some());
    }
}
