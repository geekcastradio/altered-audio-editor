// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Small text and key rules the interface uses: the search boxes' word match, the open source
//! notices filter, the key a media file and its audio stream are held under, which files may hold
//! several audio streams, a stream's short description, how far one playhead key step moves, and
//! the lines pasted into an assistant program to connect it.
//! The Rust copy of `src/app/text-match.ts`, `src/app/notices.ts`, `src/app/media-source.ts`,
//! `stepPixels` in `src/app/playhead-keys.ts` and `src/app/assistant/setup-lines.ts`, tested against `shared-fixtures/text-rules.json`.

use crate::js_compat::{is_js_space, js_string_to_number, js_trim};

/// Search boxes match every word typed, in any order and in any of the fields. Case is ignored.
/// Empty text matches everything.
pub fn matches_words(query: &str, fields: &[&str]) -> bool {
    let q = query.to_lowercase();
    let words: Vec<&str> = q.split(is_js_space).filter(|w| !w.is_empty()).collect();
    if words.is_empty() {
        return true;
    }
    let text: Vec<String> = fields.iter().map(|f| f.to_lowercase()).collect();
    words.iter().all(|w| text.iter().any(|f| f.contains(w)))
}

/// One line of Help > About > Open source notices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub name: String,
    pub version: String,
    pub license: String,
    pub kind: String,
}

/// The notices whose name or licence contains the search text, ignoring case.
pub fn filter_notices(all: &[Notice], query: &str) -> Vec<Notice> {
    let q = js_trim(query).to_lowercase();
    if q.is_empty() {
        return all.to_vec();
    }
    all.iter()
        .filter(|n| n.name.to_lowercase().contains(&q) || n.license.to_lowercase().contains(&q))
        .cloned()
        .collect()
}

const SEP: char = '\u{1}';

/// The key for a file and the audio stream chosen from it. No stream gives the plain path.
pub fn source_key(path: &str, stream: Option<u32>) -> String {
    match stream {
        None => path.to_string(),
        Some(n) => format!("{path}{SEP}{n}"),
    }
}

/// The file path and stream a source key stands for.
pub fn split_source_key(key: &str) -> (String, Option<u64>) {
    let Some(i) = key.rfind(SEP) else {
        return (key.to_string(), None);
    };
    let tail = &key[i + SEP.len_utf8()..];
    match js_string_to_number(tail) {
        Some(n) if n.is_finite() && n.fract() == 0.0 && n >= 0.0 && n <= u64::MAX as f64 => {
            (key[..i].to_string(), Some(n as u64))
        }
        _ => (key.to_string(), None),
    }
}

const MANY_STREAMS: [&str; 10] = [
    "mp4", "m4v", "mov", "mkv", "mka", "webm", "ogv", "ts", "mts", "m2ts",
];

/// Whether a file of this kind can hold several audio streams, such as a video with more than one
/// language. Other files are never asked.
pub fn may_have_many_streams(path: &str) -> bool {
    match path.rfind('.') {
        Some(dot) => MANY_STREAMS.contains(&path[dot + 1..].to_lowercase().as_str()),
        None => false,
    }
}

/// One audio stream of a file.
#[derive(Debug, Clone, PartialEq)]
pub struct Stream {
    pub number: u32,
    pub codec: String,
    pub channels: Option<u32>,
    pub language: Option<String>,
    pub name: Option<String>,
}

/// What one audio stream is, in a few words: its title, language, channels and codec.
pub fn stream_label(s: &Stream) -> String {
    let layout = match s.channels {
        Some(1) => "mono".to_string(),
        Some(2) => "stereo".to_string(),
        Some(n) if n > 0 => format!("{n} channels"),
        _ => String::new(),
    };
    let lang = match s.language.as_deref() {
        Some(l) if !l.is_empty() && l != "und" => l,
        _ => "",
    };
    let name = s.name.as_deref().map(js_trim).unwrap_or("");
    let main = if !name.is_empty() {
        name.to_string()
    } else if !lang.is_empty() {
        lang.to_string()
    } else {
        format!("Audio {}", s.number)
    };
    let first = if !name.is_empty() && !lang.is_empty() {
        lang
    } else {
        ""
    };
    let rest: Vec<&str> = [first, layout.as_str(), s.codec.as_str()]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect();
    if rest.is_empty() {
        main
    } else {
        format!("{main} ({})", rest.join(", "))
    }
}

/// How many pixels a playhead key step covers: a tap moves a visible 4 px, and holding the key
/// speeds up (`streak` is how many steps came in a row, each within a moment of the last).
pub fn step_pixels(streak: i64) -> u32 {
    if streak > 24 {
        48
    } else if streak > 12 {
        24
    } else if streak > 5 {
        12
    } else {
        4
    }
}

/// One line a person pastes into an assistant program to connect it to the editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupLine {
    pub client: &'static str,
    pub whence: &'static str,
    pub text: String,
}

const NAME: &str = "altered-audio-editor";

fn setup_json(path: &str) -> String {
    let doc = serde_json::json!({ "mcpServers": { NAME: { "command": path } } });
    serde_json::to_string_pretty(&doc).expect("json")
}

/// The lines for connecting an assistant, naming the companion program by its full path.
pub fn setup_lines(path: &str) -> Vec<SetupLine> {
    vec![
        SetupLine {
            client: "Claude Desktop",
            whence: "Add to claude_desktop_config.json (Settings > Developer > Edit Config), then restart it.",
            text: setup_json(path),
        },
        SetupLine {
            client: "Claude Code",
            whence: "Run once in a terminal. Needs the claude command: the Claude Code desktop app does not add it. Install it with: irm https://claude.ai/install.ps1 | iex (PowerShell), then open a new terminal.",
            text: format!("claude mcp add {NAME} -- \"{path}\""),
        },
        SetupLine {
            client: "Gemini CLI",
            whence: "Add to settings.json in your .gemini folder.",
            text: setup_json(path),
        },
        SetupLine {
            client: "LM Studio and other local programs",
            whence: "Add to the program's MCP settings file (mcp.json in LM Studio).",
            text: setup_json(path),
        },
    ]
}
