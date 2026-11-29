// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Music Remover's side of the separator: where it lives, whether a model file is the right
//! kind, and how its progress lines read. The separator itself is a separate program
//! (`src-tauri/separator`), so a crash in it never takes the editor down.

use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// The name the model file is kept under, in the models folder of the app's settings.
pub const MODEL_FILE: &str = "htdemucs.safetensors";

/// A real model file is tens of megabytes; this keeps out files that are plainly something else.
const MIN_MODEL_BYTES: u64 = 20 * 1024 * 1024;
const MAX_MODEL_BYTES: u64 = 1024 * 1024 * 1024;
const MAX_HEADER_BYTES: u64 = 16 * 1024 * 1024;

/// The separator program, next to the editor's own file. None when this build has none.
pub fn separator_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let name = if cfg!(windows) {
        "altered-separator.exe"
    } else {
        "altered-separator"
    };
    let path = exe.parent()?.join(name);
    path.is_file().then_some(path)
}

/// Checks that `path` looks like a model file of the kind the separator reads: a safetensors file
/// of a believable size, with a readable list of its tensors at the front.
pub fn check_model_file(path: &Path) -> Result<(), String> {
    let size = std::fs::metadata(path)
        .map_err(|e| format!("Could not read {}: {e}", path.display()))?
        .len();
    if !(MIN_MODEL_BYTES..=MAX_MODEL_BYTES).contains(&size) {
        return Err(format!(
            "That file is {:.1} MB. The model (htdemucs.safetensors) is about 84 MB.",
            size as f64 / 1_048_576.0
        ));
    }
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut len = [0u8; 8];
    file.read_exact(&mut len)
        .map_err(|_| "That file could not be read.".to_string())?;
    let header = u64::from_le_bytes(len);
    if !(2..=MAX_HEADER_BYTES).contains(&header) || header + 8 > size {
        return Err("That is not a .safetensors model file.".into());
    }
    let mut text = vec![0u8; header as usize];
    file.read_exact(&mut text)
        .map_err(|_| "That file could not be read.".to_string())?;
    let json: serde_json::Value = serde_json::from_slice(&text)
        .map_err(|_| "That is not a .safetensors model file.".to_string())?;
    match json.as_object() {
        Some(o) if o.len() >= 10 => Ok(()),
        _ => Err("That is not a .safetensors model file.".into()),
    }
}

/// One line the separator printed.
#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    Status(String),
    Progress(f64),
    Done { voice: PathBuf, music: PathBuf },
    Error(String),
}

#[derive(Deserialize)]
struct Raw {
    status: Option<String>,
    progress: Option<f64>,
    done: Option<RawDone>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct RawDone {
    voice: PathBuf,
    music: PathBuf,
}

/// Reads one line of the separator's output. Lines it does not know are ignored.
pub fn parse_line(line: &str) -> Option<Line> {
    let raw: Raw = serde_json::from_str(line.trim()).ok()?;
    if let Some(e) = raw.error {
        return Some(Line::Error(e));
    }
    if let Some(d) = raw.done {
        return Some(Line::Done {
            voice: d.voice,
            music: d.music,
        });
    }
    if let Some(p) = raw.progress {
        return Some(Line::Progress(p.clamp(0.0, 1.0)));
    }
    raw.status.map(Line::Status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn model_with(tensors: usize, pad: usize) -> PathBuf {
        let mut header = String::from("{");
        for i in 0..tensors {
            if i > 0 {
                header.push(',');
            }
            header.push_str(&format!(
                "\"t{i}\":{{\"dtype\":\"F32\",\"shape\":[1],\"data_offsets\":[0,4]}}"
            ));
        }
        header.push('}');
        let path = std::env::temp_dir().join(format!(
            "altered-model-{}-{tensors}-{pad}.safetensors",
            std::process::id()
        ));
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all(&(header.len() as u64).to_le_bytes()).unwrap();
        f.write_all(header.as_bytes()).unwrap();
        f.write_all(&vec![0u8; pad]).unwrap();
        path
    }

    #[test]
    fn accepts_a_believable_model_file() {
        let p = model_with(40, 25 * 1024 * 1024);
        assert_eq!(check_model_file(&p), Ok(()));
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn refuses_small_files_and_files_that_are_not_safetensors() {
        let small = model_with(40, 100);
        assert!(check_model_file(&small)
            .unwrap_err()
            .contains("about 84 MB"));
        let few = model_with(3, 25 * 1024 * 1024);
        assert!(check_model_file(&few)
            .unwrap_err()
            .contains("not a .safetensors"));
        let junk = std::env::temp_dir().join(format!("altered-junk-{}.bin", std::process::id()));
        std::fs::write(&junk, vec![0x41u8; 25 * 1024 * 1024]).unwrap();
        assert!(check_model_file(&junk)
            .unwrap_err()
            .contains("not a .safetensors"));
        for p in [small, few, junk] {
            let _ = std::fs::remove_file(p);
        }
    }

    #[test]
    fn reads_the_separators_lines() {
        assert_eq!(
            parse_line(r#"{"status":"Separating"}"#),
            Some(Line::Status("Separating".into()))
        );
        assert_eq!(
            parse_line(r#"{"progress":0.25}"#),
            Some(Line::Progress(0.25))
        );
        assert_eq!(parse_line(r#"{"progress":7}"#), Some(Line::Progress(1.0)));
        assert_eq!(
            parse_line(r#"{"error":"No graphics card"}"#),
            Some(Line::Error("No graphics card".into()))
        );
        assert_eq!(
            parse_line(r#"{"done":{"voice":"a.wav","music":"b.wav"}}"#),
            Some(Line::Done {
                voice: "a.wav".into(),
                music: "b.wav".into()
            })
        );
        assert_eq!(parse_line("not json"), None);
        assert_eq!(parse_line(r#"{"other":1}"#), None);
    }
}
