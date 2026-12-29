// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The updater. This is the only code of the program that goes online, and it does so only when it
//! is started for it: when the user picks Help > Check for Updates, or turned on the check that is
//! off by default. It reads one file, `latest.json`, from the project's own releases, and downloads
//! only from there.
//!
//! The window starts this same program with `AAE_UPDATE` set. No window opens; the answer goes back
//! as lines of JSON.
//!
//! - `check` answers `{"found": ...}` (null when up to date) or `{"error": "..."}`.
//! - `install` downloads, checks the signature, answers `{"ready": true}`, and waits for a line on
//!   its input. By then the window that asked has closed, so nothing of the program is in use.
//!
//! What is installed must be signed with the project's key. The files, `latest.json` and the key are
//! the ones versions before this updater used, so either can follow the other. How a new version is
//! put in place follows the Tauri updater plug-in (MIT or Apache-2.0, see ATTRIBUTION.md).

mod place;

use std::io::{BufRead, Read, Write};
use std::path::Path;
use std::time::Duration;

use base64::Engine;
use serde_json::{json, Value};

pub const ENV: &str = "AAE_UPDATE";

const LATEST: &str =
    "https://github.com/geekcastradio/altered-audio-editor/releases/latest/download/latest.json";
/// Where a new version may be downloaded from. Anything else in `latest.json` is refused.
const OWN: &str = "https://github.com/geekcastradio/altered-audio-editor/releases/";
/// The project's public key (minisign, in base64). The same as in `src-tauri/tauri.conf.json`.
const KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDNGMUQyMEI3NjdFNTFBOUMKUldTY0d1Vm50eUFkUDZxNVdxK2dxV0llVVl3M25hazNLaW9BS2xLM3ZCbVdHdCtmQXp1MzNhR3AK";
/// More than any release holds, so a wrong answer cannot fill the memory.
const MOST: u64 = 1 << 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    Check,
    Install,
}

fn job_of(v: &str) -> Option<Job> {
    match v {
        "check" => Some(Job::Check),
        "install" => Some(Job::Install),
        _ => None,
    }
}

/// What this run was started for. The name is taken out of the environment, so the program an
/// installer starts afterwards opens as usual.
pub fn asked() -> Option<Job> {
    let job = job_of(&std::env::var(ENV).ok()?);
    std::env::remove_var(ENV);
    job
}

/// Where new versions come from and who signs them. The program uses `Source::own`; tests bring
/// their own.
#[derive(Debug, Clone)]
pub struct Source {
    pub latest: String,
    pub downloads: String,
    pub key: String,
}

impl Source {
    pub fn own() -> Self {
        Self {
            latest: LATEST.into(),
            downloads: OWN.into(),
            key: KEY.into(),
        }
    }
}

/// The name `latest.json` has for this system and processor.
pub fn platform() -> String {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        os => os,
    };
    format!("{os}-{}", std::env::consts::ARCH)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub version: String,
    pub notes: Option<String>,
    url: String,
    signature: String,
}

fn newer(found: &str, current: &str) -> bool {
    let read = |v: &str| semver::Version::parse(v.trim_start_matches('v')).ok();
    matches!((read(found), read(current)), (Some(a), Some(b)) if a > b)
}

/// The version `latest.json` names, when it is newer than `current` and has a file for `platform`.
fn newer_in(
    latest: &Value,
    current: &str,
    platform: &str,
    downloads: &str,
) -> Result<Option<Found>, String> {
    let version = latest["version"]
        .as_str()
        .ok_or("The answer from the releases page could not be read.")?;
    if !newer(version, current) {
        return Ok(None);
    }
    let file = &latest["platforms"][platform];
    let (Some(url), Some(signature)) = (file["url"].as_str(), file["signature"].as_str()) else {
        return Err(format!(
            "Version {version} is out, but has no file for this system."
        ));
    };
    if !url.starts_with(downloads) {
        return Err("The new version is not on the project's own releases page.".into());
    }
    Ok(Some(Found {
        version: version.into(),
        notes: latest["notes"].as_str().map(String::from),
        url: url.into(),
        signature: signature.into(),
    }))
}

/// What the connection is encrypted with: the same library the program has had in it all along.
/// The newer choice needs a C build of its own on every system.
#[allow(deprecated)]
fn encryption() -> std::sync::Arc<rustls::crypto::CryptoProvider> {
    std::sync::Arc::new(rustls::crypto::ring::default_provider())
}

/// Fetches one address. `url` always comes from a `Source`.
fn get(url: &str, most: u64) -> Result<Vec<u8>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .https_only(url.starts_with("https://"))
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .unversioned_rustls_crypto_provider(encryption())
                .build(),
        )
        .user_agent("altered-audio-editor-updater")
        .build()
        .into();
    let mut answer = agent.get(url).call().map_err(|e| match e {
        ureq::Error::StatusCode(n) => format!("The releases page answered with error {n}."),
        e => format!("The releases page could not be reached ({e})."),
    })?;
    let mut out = Vec::new();
    answer
        .body_mut()
        .as_reader()
        .take(most + 1)
        .read_to_end(&mut out)
        .map_err(|e| format!("The download broke off ({e})."))?;
    if out.len() as u64 > most {
        return Err("The download is larger than a release can be.".into());
    }
    Ok(out)
}

/// Looks for a newer version than `current`.
pub fn check(from: &Source, current: &str) -> Result<Option<Found>, String> {
    let text = get(&from.latest, 4 << 20)?;
    let latest: Value = serde_json::from_slice(&text)
        .map_err(|_| "The answer from the releases page could not be read.")?;
    newer_in(&latest, current, &platform(), &from.downloads)
}

fn text_of(base64: &str) -> Option<String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(base64.trim())
        .ok()?;
    String::from_utf8(bytes).ok()
}

/// Whether `data` is what the holder of `key` signed, for this version. The version is in the part
/// of the signature that is signed too, so an older release cannot be passed off as a new one.
fn signed(data: &[u8], signature: &str, key: &str, version: &str) -> Result<(), String> {
    let wrong = || "The download is not signed by the project, so it was not used.".to_string();
    let key = text_of(key).ok_or_else(wrong)?;
    let key = minisign_verify::PublicKey::decode(&key).map_err(|_| wrong())?;
    let signature = text_of(signature).ok_or_else(wrong)?;
    let signature = minisign_verify::Signature::decode(&signature).map_err(|_| wrong())?;
    key.verify(data, &signature, true).map_err(|_| wrong())?;
    let said = signature
        .trusted_comment()
        .split('\t')
        .find_map(|f| f.strip_prefix("version:"));
    match said {
        Some(v) if v.trim_start_matches('v') != version.trim_start_matches('v') => Err(format!(
            "The download is version {v}, not {version}, so it was not used."
        )),
        _ => Ok(()),
    }
}

/// Downloads a version and checks who signed it.
pub fn download(from: &Source, found: &Found) -> Result<Vec<u8>, String> {
    let data = get(&found.url, MOST)?;
    signed(&data, &found.signature, &from.key, &found.version)?;
    Ok(data)
}

pub use place::{can_install, from_store, install};

fn say(v: &Value) {
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}

fn info(f: &Found, current: &str) -> Value {
    json!({
        "version": f.version, "current": current, "notes": f.notes, "canInstall": can_install(),
    })
}

fn work(from: &Source, job: Job, current: &str) -> Result<(), String> {
    if from_store() {
        return Err("The Microsoft Store keeps this copy up to date.".into());
    }
    let found = check(from, current)?;
    if job == Job::Check {
        say(&json!({ "found": found.map(|f| info(&f, current)) }));
        return Ok(());
    }
    if !can_install() {
        return Err(
            "This copy cannot update itself. Download the new version from the releases page."
                .into(),
        );
    }
    let found = found.ok_or("There is no newer version.")?;
    let data = download(from, &found)?;
    say(&json!({ "ready": true }));
    // Only the word that the window is about to close starts the installer. If the window went
    // away without saying it, nothing is installed.
    let mut line = String::new();
    let told = std::io::stdin().lock().read_line(&mut line);
    if told.is_err() || line.trim() != "go" {
        return Ok(());
    }
    std::thread::sleep(Duration::from_secs(2));
    install(&data, &found.version)
}

/// Does what this run was started for and gives the exit code. `current` is this program's version.
pub fn run(job: Job, current: &str) -> i32 {
    match work(&Source::own(), job, current) {
        Ok(()) => 0,
        Err(e) => {
            say(&json!({ "error": e }));
            1
        }
    }
}

/// Whether a file with this name lies beside the program.
fn beside(exe: &Path, name: &str) -> bool {
    exe.parent().is_some_and(|d| d.join(name).is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_two_jobs_are_taken() {
        assert_eq!(job_of("check"), Some(Job::Check));
        assert_eq!(job_of("install"), Some(Job::Install));
        assert_eq!(job_of(""), None);
        assert_eq!(job_of("1"), None);
    }

    fn latest(version: &str, url: &str) -> Value {
        json!({ "version": version, "notes": "New", "platforms": {
            "windows-x86_64": { "url": url, "signature": "s" } } })
    }

    #[test]
    fn only_a_newer_version_from_our_own_page_is_found() {
        let ours = format!("{OWN}download/v0.76.0/a.exe");
        let look = |v: &str, url: &str, on: &str| newer_in(&latest(v, url), "0.75.34", on, OWN);
        let found = look("0.76.0", &ours, "windows-x86_64").unwrap().unwrap();
        assert_eq!(
            (found.version.as_str(), found.url),
            ("0.76.0", ours.clone())
        );
        assert_eq!(look("0.75.34", &ours, "windows-x86_64").unwrap(), None);
        assert_eq!(look("0.75.9", &ours, "windows-x86_64").unwrap(), None);
        assert!(look("0.76.0", &ours, "linux-aarch64").is_err());
        for bad in [
            "https://example.com/a.exe",
            "http://github.com/geekcastradio/altered-audio-editor/releases/a.exe",
            "https://github.com/someone/altered-audio-editor/releases/a.exe",
        ] {
            assert!(look("0.76.0", bad, "windows-x86_64").is_err(), "{bad}");
        }
        assert!(newer_in(&json!({}), "0.75.34", "windows-x86_64", OWN).is_err());
    }

    #[test]
    fn the_key_and_the_address_are_the_ones_older_versions_use() {
        let conf: Value = serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
        let old = &conf["plugins"]["updater"];
        assert_eq!(old["pubkey"], KEY);
        assert_eq!(old["endpoints"], json!([LATEST]));
    }

    #[ignore = "goes online: run by hand, or by the updater check on GitHub"]
    #[test]
    fn the_real_releases_page_answers() {
        let found = check(&Source::own(), "0.1.0").unwrap().unwrap();
        assert!(newer(&found.version, "0.75.0") && found.url.starts_with(OWN));
        let data = download(&Source::own(), &found).unwrap();
        assert!(data.len() > 10_000_000);
    }
}
