// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The User Guide's pictures, drawn from the same SVG files the web page shows. They are our own
//! and use only plain shapes and text, which is what is read here.

use crate::shell::P;
use crate::theme::semibold;
use egui::{pos2, vec2, Align2, Color32, FontFamily, FontId, Pos2, Rect, Shape, Stroke};
use std::collections::HashMap;
use std::sync::OnceLock;

/// One shape: what it is and its attributes.
struct Part {
    tag: String,
    set: HashMap<String, String>,
    text: String,
}

struct Art {
    wide: f32,
    high: f32,
    parts: Vec<Part>,
}

macro_rules! art {
    ($($n:literal),* $(,)?) => {
        [$(($n, include_str!(concat!("../../src/app/guide/images/", $n, ".svg")))),*]
    };
}

const FILES: [(&str, &str); 16] = art![
    "before-record",
    "clean-up",
    "find-music",
    "video-window",
    "automation",
    "bus-routing",
    "controllers",
    "editor-overview",
    "fill-click",
    "multi-mic",
    "panel-keys",
    "process-chain",
    "remote-guest",
    "ripple-gap",
    "sync-lock",
    "takes-comping",
];

fn read(svg: &str) -> Option<Art> {
    let doc = roxmltree::Document::parse(svg).ok()?;
    let root = doc.root_element();
    let mut size = root.attribute("viewBox")?.split_whitespace().skip(2);
    let mut next = || size.next()?.parse::<f32>().ok();
    let (wide, high) = (next()?, next()?);
    let parts = root
        .children()
        .filter(roxmltree::Node::is_element)
        .map(|n| Part {
            tag: n.tag_name().name().to_string(),
            set: n
                .attributes()
                .map(|a| (a.name().to_string(), a.value().to_string()))
                .collect(),
            text: n.text().unwrap_or_default().to_string(),
        })
        .collect();
    Some(Art { wide, high, parts })
}

fn art(name: &str) -> Option<&'static Art> {
    static ALL: OnceLock<HashMap<&'static str, Art>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let read = |(n, svg): (&'static str, &str)| Some((n, read(svg)?));
        FILES.into_iter().filter_map(read).collect()
    });
    all.get(name)
}

/// How high the picture is when it is `wide`.
pub fn height(name: &str, wide: f32) -> f32 {
    art(name).map_or(0.0, |a| a.high * wide / a.wide)
}

impl Part {
    fn num(&self, k: &str) -> f32 {
        self.set.get(k).and_then(|v| v.parse().ok()).unwrap_or(0.0)
    }

    fn colour(&self, k: &str) -> Option<Color32> {
        let v = self.set.get(k)?.strip_prefix('#')?;
        let v = if v.len() == 3 {
            v.chars().flat_map(|c| [c, c]).collect()
        } else {
            v.to_string()
        };
        let n = u32::from_str_radix(&v, 16).ok()?;
        let share = if self.set.contains_key("opacity") {
            self.num("opacity")
        } else {
            1.0
        };
        let c = Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8);
        Some(c.gamma_multiply(share))
    }

    fn points(&self) -> Vec<Pos2> {
        let v: Vec<f32> = self
            .set
            .get("points")
            .map(|p| p.split([' ', ',']).filter_map(|n| n.parse().ok()).collect())
            .unwrap_or_default();
        v.chunks(2)
            .filter(|c| c.len() == 2)
            .map(|c| pos2(c[0], c[1]))
            .collect()
    }

    /// A path of straight lines, as its pieces.
    fn path(&self) -> Vec<Vec<Pos2>> {
        let mut out: Vec<Vec<Pos2>> = Vec::new();
        let d = self.set.get("d").map_or("", String::as_str);
        let mut at = pos2(0.0, 0.0);
        let mut rest = d;
        while let Some(i) = rest.find(|c: char| c.is_ascii_alphabetic()) {
            let (what, after) = (rest.as_bytes()[i] as char, &rest[i + 1..]);
            let end = after
                .find(|c: char| c.is_ascii_alphabetic())
                .unwrap_or(after.len());
            let n: Vec<f32> = after[..end]
                .replace('-', " -")
                .split([' ', ','])
                .filter_map(|n| n.parse().ok())
                .collect();
            rest = &after[end..];
            let one = |k: usize| n.get(k).copied().unwrap_or(0.0);
            at = match what {
                'M' | 'L' => pos2(one(0), one(1)),
                'm' | 'l' => at + vec2(one(0), one(1)),
                'H' => pos2(one(0), at.y),
                'h' => at + vec2(one(0), 0.0),
                'V' => pos2(at.x, one(0)),
                'v' => at + vec2(0.0, one(0)),
                'z' | 'Z' => out.last().and_then(|p| p.first()).copied().unwrap_or(at),
                _ => at,
            };
            if matches!(what, 'M' | 'm') || out.is_empty() {
                out.push(vec![at]);
            } else if let Some(p) = out.last_mut() {
                p.push(at);
            }
            // More pairs after a move or a line are lines.
            for more in n.get(2..).unwrap_or_default().chunks(2) {
                if let ([x, y], true) = (more, matches!(what, 'M' | 'L' | 'm' | 'l')) {
                    at = if what.is_uppercase() {
                        pos2(*x, *y)
                    } else {
                        at + vec2(*x, *y)
                    };
                    if let Some(p) = out.last_mut() {
                        p.push(at);
                    }
                }
            }
        }
        out
    }
}

pub(crate) fn draw(p: &P, b: Rect, name: &str) {
    let Some(a) = art(name) else { return };
    let by = b.width() / a.wide;
    let at = |q: Pos2| b.min + q.to_vec2() * by;
    for part in &a.parts {
        let line = part.colour("stroke").map(|c| {
            let w = if part.set.contains_key("stroke-width") {
                part.num("stroke-width")
            } else {
                1.0
            };
            Stroke::new(w * by, c)
        });
        let fill = part.colour("fill");
        match part.tag.as_str() {
            "rect" => {
                let from = at(pos2(part.num("x"), part.num("y")));
                let size = vec2(part.num("width"), part.num("height")) * by;
                let (one, round) = (Rect::from_min_size(from, size), part.num("rx") * by);
                if let Some(c) = fill {
                    p.p.rect_filled(one, round, c);
                }
                if let Some(s) = line {
                    p.p.rect_stroke(one, round, s, egui::StrokeKind::Middle);
                }
            }
            "circle" => {
                let (c, size) = (at(pos2(part.num("cx"), part.num("cy"))), part.num("r") * by);
                if let Some(f) = fill {
                    p.p.circle_filled(c, size, f);
                }
                if let Some(s) = line {
                    p.p.circle_stroke(c, size, s);
                }
            }
            "line" => {
                let ends = [
                    at(pos2(part.num("x1"), part.num("y1"))),
                    at(pos2(part.num("x2"), part.num("y2"))),
                ];
                let Some(s) = line else { continue };
                if let Some(d) = part.set.get("stroke-dasharray") {
                    let mut n = d.split([' ', ',']).filter_map(|n| n.parse::<f32>().ok());
                    let on = n.next().unwrap_or(4.0) * by;
                    let off = n.next().map_or(on, |v| v * by);
                    p.p.extend(Shape::dashed_line(&ends, s, on, off));
                } else {
                    p.p.line_segment(ends, s);
                }
            }
            "polygon" | "polyline" | "path" => {
                let pieces = if part.tag == "path" {
                    part.path()
                } else {
                    vec![part.points()]
                };
                for piece in pieces {
                    let q: Vec<Pos2> = piece.into_iter().map(at).collect();
                    match (fill, line) {
                        (Some(f), s) if q.len() > 2 => {
                            p.p.add(Shape::convex_polygon(q, f, s.unwrap_or(Stroke::NONE)));
                        }
                        (_, Some(s)) if q.len() > 1 => {
                            p.p.add(Shape::line(q, s));
                        }
                        _ => {}
                    }
                }
            }
            "text" => {
                let size = part.num("font-size").max(8.0) * by;
                let strong = part.set.get("font-weight").is_some_and(|w| w != "400");
                let family = if strong {
                    semibold()
                } else {
                    FontFamily::Proportional
                };
                // A picture's text stands on its line; here text is placed by its middle.
                let where_ = at(pos2(part.num("x"), part.num("y"))) - vec2(0.0, size * 0.33);
                let align = match part.set.get("text-anchor").map(String::as_str) {
                    Some("middle") => Align2::CENTER_CENTER,
                    Some("end") => Align2::RIGHT_CENTER,
                    _ => Align2::LEFT_CENTER,
                };
                let c = fill.unwrap_or(Color32::WHITE);
                p.p.text(where_, align, &part.text, FontId::new(size, family), c);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_the_guide_names_is_here_and_uses_only_shapes_drawn_here() {
        let guide = include_str!("../../src/app/guide/guide.md");
        let known = [
            "rect", "circle", "line", "polygon", "polyline", "path", "text", "metadata",
        ];
        for (name, _) in FILES {
            let a = art(name).unwrap_or_else(|| panic!("{name} cannot be read"));
            assert!(a.parts.len() > 3, "{name}");
            for p in &a.parts {
                assert!(known.contains(&p.tag.as_str()), "{name}: {}", p.tag);
            }
        }
        for piece in guide.split("](").skip(1) {
            let to = piece.split(')').next().unwrap_or_default();
            if to.ends_with(".svg") || art(to).is_some() {
                let name = to.trim_end_matches(".svg").rsplit('/').next().unwrap();
                assert!(art(name).is_some(), "{name}");
            }
        }
    }

    #[test]
    fn a_path_of_lines_is_read_in_pieces() {
        let part = Part {
            tag: "path".into(),
            set: [("d".to_string(), "M1,2V5M3,4l2-1h3z".to_string())].into(),
            text: String::new(),
        };
        let p = part.path();
        assert_eq!(p[0], [pos2(1.0, 2.0), pos2(1.0, 5.0)]);
        assert_eq!(p[1][1], pos2(5.0, 3.0));
        assert_eq!(p[1].last(), Some(&pos2(3.0, 4.0)));
    }
}
