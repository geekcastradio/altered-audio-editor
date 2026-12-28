// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The updater against a small server on this computer, with a key made for the tests.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

use altered_updater::{check, download, platform, Source};

const KEY: &str = include_str!("data/key.pub");
const SIGNATURE: &str = include_str!("data/new.bin.sig");
const NEW: &[u8] = include_bytes!("data/new.bin");

/// Serves `latest.json`, the file it names, and the same file with one byte changed.
fn server(version: &'static str) -> Source {
    let on = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", on.local_addr().unwrap());
    let base = at.clone();
    std::thread::spawn(move || {
        for s in on.incoming().flatten() {
            let mut lines = BufReader::new(s.try_clone().unwrap()).lines();
            let first = lines.next().unwrap().unwrap();
            while lines.next().is_some_and(|l| l.is_ok_and(|l| !l.is_empty())) {}
            let what = first.split(' ').nth(1).unwrap().to_string();
            let latest = |file: &str| {
                serde_json::json!({ "version": version, "notes": "What is new", "platforms": {
                    platform(): { "url": format!("{base}/files/{file}"), "signature": SIGNATURE },
                }})
                .to_string()
                .into_bytes()
            };
            let (code, body) = match what.as_str() {
                "/latest.json" => (200, latest("new.bin")),
                "/changed.json" => (200, latest("changed.bin")),
                "/files/new.bin" => (200, NEW.to_vec()),
                "/files/changed.bin" => {
                    let mut b = NEW.to_vec();
                    b[10] ^= 1;
                    (200, b)
                }
                "/words" => (200, b"not a list".to_vec()),
                _ => (404, Vec::new()),
            };
            let mut s = s;
            let _ = write!(
                s,
                "HTTP/1.1 {code} OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = s.write_all(&body);
        }
    });
    Source {
        latest: format!("{at}/latest.json"),
        downloads: format!("{at}/files/"),
        key: KEY.into(),
    }
}

#[test]
fn a_newer_version_is_found_downloaded_and_checked() {
    let from = server("9.0.0");
    let found = check(&from, "0.75.34").unwrap().unwrap();
    assert_eq!(found.version, "9.0.0");
    assert_eq!(found.notes.as_deref(), Some("What is new"));
    assert_eq!(download(&from, &found).unwrap(), NEW);
    assert_eq!(check(&from, "9.0.0").unwrap(), None);
}

#[test]
fn a_changed_file_or_another_key_is_refused() {
    let mut from = server("9.0.0");
    from.latest = from.latest.replace("latest", "changed");
    let found = check(&from, "0.75.34").unwrap().unwrap();
    assert!(download(&from, &found).unwrap_err().contains("not signed"));

    // The right file under a version it was not signed for: an old release passed off as new.
    let from = server("9.0.1");
    let found = check(&from, "0.75.34").unwrap().unwrap();
    assert!(download(&from, &found).unwrap_err().contains("9.0.0"));

    let mut from = server("9.0.0");
    from.key = Source::own().key;
    let found = check(&from, "0.75.34").unwrap().unwrap();
    assert!(download(&from, &found).unwrap_err().contains("not signed"));
}

#[test]
fn a_page_that_is_missing_or_wrong_says_so() {
    let from = server("9.0.0");
    let with = |page: &str| Source {
        latest: from.latest.replace("latest.json", page),
        ..from.clone()
    };
    assert!(check(&with("nothing"), "0.75.34")
        .unwrap_err()
        .contains("404"));
    assert!(check(&with("words"), "0.75.34").is_err());
    let gone = Source {
        latest: "http://127.0.0.1:1/latest.json".into(),
        ..from.clone()
    };
    assert!(check(&gone, "0.75.34").is_err());
}
