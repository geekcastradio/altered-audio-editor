// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Caption and subtitle files, through ArtCraft's `craft-captions` (MIT OR Apache-2.0, pinned in
//! `Cargo.toml`). Our own types stand between the rest of the program and that crate. It reads a
//! caption file into plain cues (seconds and text) and writes cues as SRT, WebVTT or TTML.
//! Nothing in the program makes cues from speech yet (transcription is not built); chapters
//! are the one source today.

use craft_captions::{Cue, Document, Format, Tick, WriteOptions};

use crate::markers::Chapter;

/// A caption file is refused above this size before it is read (the crate itself stops at 64 MiB).
pub const MAX_BYTES: usize = 64 * 1024 * 1024;

/// One caption as the program sees it: seconds and plain text.
#[derive(Debug, Clone, PartialEq)]
pub struct CaptionCue {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

/// The file kinds the program writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptionKind {
    Srt,
    WebVtt,
    Ttml,
}

impl CaptionKind {
    /// File extension without the dot.
    pub fn extension(self) -> &'static str {
        match self {
            CaptionKind::Srt => "srt",
            CaptionKind::WebVtt => "vtt",
            CaptionKind::Ttml => "ttml",
        }
    }

    fn format(self) -> Format {
        match self {
            CaptionKind::Srt => Format::Srt,
            CaptionKind::WebVtt => Format::WebVtt,
            CaptionKind::Ttml => Format::Ttml,
        }
    }
}

fn tick(seconds: f64) -> Tick {
    Tick::from_seconds_f64(if seconds.is_finite() {
        seconds.max(0.0)
    } else {
        0.0
    })
}

/// Reads any caption file the crate knows (SRT, WebVTT, SCC, MCC, EBU STL, TTML, ASS and more).
/// `extension` helps it guess the format. Returns the cues and the reader's warnings.
pub fn read(
    bytes: &[u8],
    extension: Option<&str>,
) -> Result<(Vec<CaptionCue>, Vec<String>), String> {
    if bytes.len() > MAX_BYTES {
        return Err("The caption file is larger than 64 MB.".into());
    }
    let format = craft_captions::detect(bytes, extension)
        .ok_or_else(|| "This is not a caption file the program knows.".to_string())?;
    let doc = craft_captions::parse(bytes, format).map_err(|e| e.to_string())?;
    let cues = doc
        .cues
        .iter()
        .map(|c| CaptionCue {
            start: c.start.seconds(),
            end: c.end.seconds(),
            text: craft_captions::plain_text(&c.text),
        })
        .collect();
    Ok((cues, doc.warnings))
}

/// Writes cues as a caption file of the given kind. Empty text is kept as an empty cue.
pub fn write(cues: &[CaptionCue], kind: CaptionKind, language: Option<&str>) -> Vec<u8> {
    let doc = Document {
        cues: cues
            .iter()
            .map(|c| Cue {
                start: tick(c.start),
                end: tick(c.end.max(c.start)),
                text: c.text.clone(),
                ..Cue::default()
            })
            .collect(),
        language: language.map(str::to_string),
        ..Document::default()
    };
    craft_captions::write(&doc, kind.format(), WriteOptions::default())
}

/// One cue per chapter, each ending where the next begins and the last at the end of the
/// episode (the same rule as the chapter WebVTT in the Publish Package).
pub fn chapter_cues(chapters: &[Chapter], duration_s: f64) -> Vec<CaptionCue> {
    chapters
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let end = chapters.get(i + 1).map_or(duration_s, |n| n.start);
            let title = c.title.split_whitespace().collect::<Vec<_>>().join(" ");
            CaptionCue {
                start: c.start,
                end: end.max(c.start),
                text: if title.is_empty() {
                    "Untitled".into()
                } else {
                    title
                },
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::publish::chapters_vtt;

    fn chapter(title: &str, start: f64) -> Chapter {
        Chapter {
            title: title.into(),
            start,
            end: None,
            kind: "chapter".into(),
            description: String::new(),
            url: None,
            image: None,
        }
    }

    #[test]
    fn reads_the_chapter_file_the_publish_package_writes() {
        let chapters = vec![
            chapter("Intro", 0.0),
            chapter("News  and\nviews", 62.345),
            chapter("", 3600.5),
        ];
        let vtt = chapters_vtt(&chapters, 4_000_000.0);
        let (cues, warnings) = read(vtt.as_bytes(), Some("vtt")).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        let ours = chapter_cues(&chapters, 4000.0);
        assert_eq!(cues.len(), 3);
        for (a, b) in cues.iter().zip(&ours) {
            assert!((a.start - b.start).abs() < 0.001, "{a:?} {b:?}");
            assert!((a.end - b.end).abs() < 0.001, "{a:?} {b:?}");
            assert_eq!(a.text, b.text);
        }
    }

    #[test]
    fn every_kind_round_trips() {
        let cues = vec![
            CaptionCue {
                start: 1.0,
                end: 2.5,
                text: "Hello there".into(),
            },
            CaptionCue {
                start: 3.25,
                end: 6.0,
                text: "Second line".into(),
            },
        ];
        for kind in [CaptionKind::Srt, CaptionKind::WebVtt, CaptionKind::Ttml] {
            let bytes = write(&cues, kind, Some("en"));
            let (back, _) = read(&bytes, Some(kind.extension())).unwrap();
            assert_eq!(back.len(), 2, "{kind:?}");
            for (a, b) in back.iter().zip(&cues) {
                assert!((a.start - b.start).abs() < 0.002, "{kind:?} {a:?}");
                assert!((a.end - b.end).abs() < 0.002, "{kind:?} {a:?}");
                assert_eq!(a.text, b.text, "{kind:?}");
            }
        }
    }

    #[test]
    fn reads_a_srt_with_a_missing_index_and_dot_milliseconds() {
        let srt =
            "1\n00:00:01.000 --> 00:00:02,500\n<i>Hi</i>\n\n00:00:03,000 --> 00:00:04,000\nBye\n";
        let (cues, _) = read(srt.as_bytes(), Some("srt")).unwrap();
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[0].text, "Hi");
        assert!((cues[0].end - 2.5).abs() < 0.001);
    }

    #[test]
    fn refuses_what_is_not_captions() {
        assert!(read(b"\x00\x01\x02 not a caption file", None).is_err());
        assert!(read(&[], Some("srt"))
            .map(|(c, _)| c.is_empty())
            .unwrap_or(true));
    }

    #[test]
    fn bad_times_do_not_panic() {
        let cues = vec![CaptionCue {
            start: f64::NAN,
            end: -5.0,
            text: "x".into(),
        }];
        let bytes = write(&cues, CaptionKind::Srt, None);
        assert!(!bytes.is_empty());
    }
}
