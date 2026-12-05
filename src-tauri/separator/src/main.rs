// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Music Remover's separator. Usage:
//!
//! `altered-separator [--arch demucs|mdx] --model <model file> --input <file.wav> --out <folder>`
//!
//! It splits the input into a voice file and a music file (`voice.wav`, `music.wav` in the
//! folder). Progress goes to standard output as one JSON object per line:
//! `{"status":"..."}`, `{"progress":0.42}`, then `{"done":{"voice":"...","music":"..."}}`
//! or `{"error":"..."}`. To cancel, the editor ends the process.

mod audio;
mod mdx;
mod onnx;
mod resample;
mod run;

use std::path::PathBuf;

fn main() {
    // Windows gives a thread 1 MB of stack, which is too little for the model's deep graph,
    // so the work runs on a thread with 8 MB, like every other system gives by default.
    let worker = std::thread::Builder::new()
        .name("separator".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(real_main)
        .expect("could not start the worker thread");
    let code = worker.join().unwrap_or_else(|_| {
        emit_error("The separator stopped unexpectedly.");
        1
    });
    std::process::exit(code);
}

fn real_main() -> i32 {
    let args = match Args::parse(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            emit_error(&e);
            return 2;
        }
    };
    let result = match args.arch {
        Arch::Demucs => run::separate(&args.model, &args.input, &args.out),
        Arch::Mdx => run::separate_mdx(&args.model, &args.input, &args.out),
    };
    match result {
        Ok(done) => {
            println!(
                "{}",
                serde_json::json!({"done": {"voice": done.voice, "music": done.music}})
            );
            0
        }
        Err(e) => {
            emit_error(&format!("{e:#}"));
            1
        }
    }
}

pub fn emit_error(message: &str) {
    println!("{}", serde_json::json!({ "error": message }));
}

pub fn emit_status(message: &str) {
    println!("{}", serde_json::json!({ "status": message }));
}

pub fn emit_progress(fraction: f64) {
    println!(
        "{}",
        serde_json::json!({ "progress": fraction.clamp(0.0, 1.0) })
    );
}

/// Which network the model file holds.
#[derive(Debug, PartialEq, Clone, Copy)]
enum Arch {
    Demucs,
    Mdx,
}

#[derive(Debug, PartialEq)]
struct Args {
    arch: Arch,
    model: PathBuf,
    input: PathBuf,
    out: PathBuf,
}

impl Args {
    fn parse(args: impl Iterator<Item = String>) -> Result<Args, String> {
        let (mut model, mut input, mut out) = (None, None, None);
        let mut arch = Arch::Demucs;
        let mut it = args;
        while let Some(flag) = it.next() {
            if flag == "--arch" {
                arch = match it.next().as_deref() {
                    Some("demucs") => Arch::Demucs,
                    Some("mdx") => Arch::Mdx,
                    _ => return Err("--arch must be demucs or mdx.".into()),
                };
                continue;
            }
            let slot = match flag.as_str() {
                "--model" => &mut model,
                "--input" => &mut input,
                "--out" => &mut out,
                other => return Err(format!("Unknown option {other}.")),
            };
            let value = it.next().ok_or(format!("{flag} needs a value."))?;
            *slot = Some(PathBuf::from(value));
        }
        Ok(Args {
            arch,
            model: model.ok_or("--model is missing.")?,
            input: input.ok_or("--input is missing.")?,
            out: out.ok_or("--out is missing.")?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Arch, Args};

    fn parse(list: &[&str]) -> Result<Args, String> {
        Args::parse(list.iter().map(|s| s.to_string()))
    }

    #[test]
    fn reads_the_three_options() {
        let a = parse(&[
            "--model",
            "m.safetensors",
            "--input",
            "in.wav",
            "--out",
            "o",
        ])
        .unwrap();
        assert_eq!(a.model.to_str(), Some("m.safetensors"));
        assert_eq!(a.input.to_str(), Some("in.wav"));
        assert_eq!(a.out.to_str(), Some("o"));
    }

    #[test]
    fn reads_the_engine_choice() {
        let a = parse(&[
            "--arch", "mdx", "--model", "m", "--input", "i", "--out", "o",
        ])
        .unwrap();
        assert_eq!(a.arch, Arch::Mdx);
        let d = parse(&["--model", "m", "--input", "i", "--out", "o"]).unwrap();
        assert_eq!(d.arch, Arch::Demucs);
        assert!(parse(&["--arch", "nope"]).is_err());
    }

    #[test]
    fn says_what_is_missing() {
        assert_eq!(
            parse(&["--model", "m", "--input", "i"]).unwrap_err(),
            "--out is missing."
        );
        assert_eq!(parse(&["--model"]).unwrap_err(), "--model needs a value.");
        assert_eq!(
            parse(&["--nope", "x"]).unwrap_err(),
            "Unknown option --nope."
        );
    }
}
