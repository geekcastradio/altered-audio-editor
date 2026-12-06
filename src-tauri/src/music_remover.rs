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

/// The MDX-Net model's file name. It is built into the installer, next to the editor, in a
/// `models` folder; a copy the person picks goes in the models folder of the app's settings.
pub const MDX_MODEL_FILE: &str = "UVR-MDX-NET-Voc_FT.onnx";

/// Which network splits the recording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Demucs,
    Mdx,
}

impl Engine {
    /// Reads the id the interface sends. Nothing at all means Demucs, the first engine built.
    pub fn from_id(id: Option<&str>) -> Result<Self, String> {
        match id {
            None | Some("") | Some("demucs") => Ok(Self::Demucs),
            Some("mdx") => Ok(Self::Mdx),
            Some(other) => Err(format!("Unknown separation engine \"{other}\".")),
        }
    }

    /// The value of the separator's `--arch` flag.
    pub fn arch(self) -> &'static str {
        match self {
            Self::Demucs => "demucs",
            Self::Mdx => "mdx",
        }
    }

    pub fn file_name(self) -> &'static str {
        match self {
            Self::Demucs => MODEL_FILE,
            Self::Mdx => MDX_MODEL_FILE,
        }
    }
}

/// The folders the installer may have put bundled files in. Windows puts them next to the editor's own
/// file. A macOS app keeps them in `Contents/Resources`, beside `Contents/MacOS`. A Linux package keeps
/// them in `lib/<app name>`, beside `bin`.
fn app_dirs_for(exe: &Path) -> Vec<PathBuf> {
    let Some(dir) = exe.parent() else {
        return Vec::new();
    };
    let mut dirs = vec![dir.to_path_buf()];
    if let Some(up) = dir.parent() {
        dirs.push(up.join("Resources"));
        let lib = up.join("lib");
        dirs.push(lib.join("Altered Audio Editor"));
        // A package that names its folder another way: any folder under lib that holds our files.
        if let Ok(entries) = std::fs::read_dir(&lib) {
            for e in entries.flatten().take(200) {
                let p = e.path();
                if p.is_dir()
                    && (p.join("models").is_dir() || p.join(separator_file_name()).is_file())
                {
                    dirs.push(p);
                }
            }
        }
    }
    dirs
}

fn app_dirs() -> Vec<PathBuf> {
    std::env::current_exe()
        .map(|e| app_dirs_for(&e))
        .unwrap_or_default()
}

fn separator_file_name() -> &'static str {
    if cfg!(windows) {
        "altered-separator.exe"
    } else {
        "altered-separator"
    }
}

/// The built-in copy of the model for `engine`, in a `models` folder in one of the app's folders.
fn bundled_model(engine: Engine) -> Option<PathBuf> {
    app_dirs()
        .into_iter()
        .map(|d| d.join("models").join(engine.file_name()))
        .find(|p| p.is_file())
}

/// Where the model for `engine` is: the built-in copy first, then the one in `models_dir`.
/// None when neither is there.
pub fn model_path(engine: Engine, models_dir: &Path) -> Option<PathBuf> {
    bundled_model(engine).or_else(|| {
        let p = models_dir.join(engine.file_name());
        p.is_file().then_some(p)
    })
}

/// True when the model for `engine` ships inside the installer.
pub fn model_is_bundled(engine: Engine) -> bool {
    bundled_model(engine).is_some()
}

/// A real model file is tens of megabytes; this keeps out files that are plainly something else.
const MIN_MODEL_BYTES: u64 = 20 * 1024 * 1024;
const MAX_MODEL_BYTES: u64 = 1024 * 1024 * 1024;
const MAX_HEADER_BYTES: u64 = 16 * 1024 * 1024;

/// The separator program, in one of the app's folders. None when this build has none.
pub fn separator_path() -> Option<PathBuf> {
    app_dirs()
        .into_iter()
        .map(|d| d.join(separator_file_name()))
        .find(|p| p.is_file())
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

/// Checks that `path` looks like an MDX-Net model: an `.onnx` file of a believable size whose
/// first byte starts an ONNX (protobuf) message.
pub fn check_onnx_file(path: &Path) -> Result<(), String> {
    let size = std::fs::metadata(path)
        .map_err(|e| format!("Could not read {}: {e}", path.display()))?
        .len();
    if !(MIN_MODEL_BYTES..=MAX_MODEL_BYTES).contains(&size) {
        return Err(format!(
            "That file is {:.1} MB. The model ({MDX_MODEL_FILE}) is about 67 MB.",
            size as f64 / 1_048_576.0
        ));
    }
    let is_onnx = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("onnx"));
    let mut first = [0u8; 1];
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    file.read_exact(&mut first)
        .map_err(|_| "That file could not be read.".to_string())?;
    if !is_onnx || first[0] != 0x08 {
        return Err("That is not an .onnx model file.".into());
    }
    Ok(())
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
    use super::app_dirs_for;
    use std::path::Path;

    #[test]
    fn bundled_files_are_looked_for_where_each_system_keeps_them() {
        let dirs = app_dirs_for(Path::new("/opt/app/Contents/MacOS/altered"));
        assert!(dirs.contains(&Path::new("/opt/app/Contents/MacOS").to_path_buf()));
        assert!(dirs.contains(&Path::new("/opt/app/Contents/Resources").to_path_buf()));
        let dirs = app_dirs_for(Path::new("/usr/bin/altered"));
        assert!(dirs.contains(&Path::new("/usr/lib/Altered Audio Editor").to_path_buf()));
    }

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
    fn engines_are_read_from_their_ids() {
        assert_eq!(Engine::from_id(None), Ok(Engine::Demucs));
        assert_eq!(Engine::from_id(Some("mdx")), Ok(Engine::Mdx));
        assert_eq!(Engine::Mdx.arch(), "mdx");
        assert!(Engine::from_id(Some("other")).is_err());
    }

    #[test]
    fn accepts_an_onnx_file_and_refuses_others() {
        let dir = std::env::temp_dir().join(format!("altered-onnx-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut body = vec![0u8; 25 * 1024 * 1024];
        body[0] = 0x08;
        let good = dir.join("m.onnx");
        std::fs::write(&good, &body).unwrap();
        assert_eq!(check_onnx_file(&good), Ok(()));
        let wrong_ext = dir.join("m.bin");
        std::fs::write(&wrong_ext, &body).unwrap();
        assert!(check_onnx_file(&wrong_ext)
            .unwrap_err()
            .contains("not an .onnx"));
        let small = dir.join("s.onnx");
        std::fs::write(&small, [0x08u8; 100]).unwrap();
        assert!(check_onnx_file(&small).unwrap_err().contains("about 67 MB"));
        let _ = std::fs::remove_dir_all(dir);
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
