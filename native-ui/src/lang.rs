// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The interface in other languages. The English words are the key: whatever is about to be
//! drawn is looked up here first, and what is not in the list stays English. So nothing else in the
//! program knows about languages, and a press on a button goes by its English name as before.
//!
//! A language is a file of its own, `languages/<code>.json`: English on the left, the other language
//! on the right. Some come with the program; more can be put in the settings folder. `{}` stands for a number or a name, in the same order on
//! both sides. `scripts/language-list.mjs` writes the list of what there is to translate.
//! See `docs/languages.md`.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock};

/// One language.
#[derive(Debug, Default)]
pub struct Words {
    plain: HashMap<String, String>,
    /// Phrases with places in them, by their first piece: the pieces between the places, and the
    /// phrase to fill in.
    filled: Vec<(Vec<String>, Vec<String>)>,
    /// What was looked up among the phrases with places, since the same words are drawn again in
    /// every frame.
    seen: Mutex<HashMap<String, Option<String>>>,
}

/// How many looked up words are kept before the list starts anew.
const KEPT: usize = 4096;

fn pieces(s: &str) -> Vec<String> {
    s.split("{}").map(str::to_string).collect()
}

impl Words {
    /// From the English phrases and what they are in the language. One whose places do not match is
    /// left out, and so is an empty one: both show in English.
    pub fn of(list: BTreeMap<String, String>) -> Words {
        let mut w = Words::default();
        for (en, to) in list {
            if to.trim().is_empty() {
                continue;
            }
            let (a, b) = (pieces(&en), pieces(&to));
            if a.len() != b.len() {
                continue;
            }
            if a.len() == 1 {
                w.plain.insert(en, to);
            } else if a.iter().any(|p| p.trim().len() > 2) {
                w.filled.push((a, b));
            }
        }
        // The one that says most is tried first.
        let said = |p: &[String]| p.iter().map(String::len).sum::<usize>();
        w.filled.sort_by_key(|(a, _)| std::cmp::Reverse(said(a)));
        w
    }

    pub fn is_empty(&self) -> bool {
        self.plain.is_empty() && self.filled.is_empty()
    }

    /// `s` in the language, when the list has it.
    pub fn get(&self, s: &str) -> Option<String> {
        if let Some(t) = self.plain.get(s) {
            return Some(t.clone());
        }
        // A menu row's three dots and a label's colon are the same words with a mark after them.
        for mark in ["...", "\u{2026}", ":"] {
            if let Some(t) = s.strip_suffix(mark).and_then(|p| self.plain.get(p)) {
                return Some(format!("{t}{mark}"));
            }
        }
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(t) = seen.get(s) {
            return t.clone();
        }
        let t = self.filled.iter().find_map(|(a, b)| fill(s, a, b));
        if seen.len() >= KEPT {
            seen.clear();
        }
        seen.insert(s.to_string(), t.clone());
        t
    }
}

/// `s` against the pieces `a`, with what stood between them put between the pieces `b`.
fn fill(s: &str, a: &[String], b: &[String]) -> Option<String> {
    let mut rest = s.strip_prefix(a[0].as_str())?;
    let mut out = b[0].clone();
    for (i, piece) in a.iter().enumerate().skip(1) {
        let last = i + 1 == a.len();
        let at = match (piece.is_empty(), last) {
            (true, true) => rest.len(),
            (true, false) => return None,
            (false, true) => rest
                .len()
                .checked_sub(piece.len())
                .filter(|_| rest.ends_with(piece.as_str()))?,
            (false, false) => rest.find(piece.as_str())?,
        };
        if at == 0 {
            return None;
        }
        out.push_str(&rest[..at]);
        out.push_str(&b[i]);
        rest = &rest[at + piece.len()..];
    }
    Some(out)
}

static ON: AtomicBool = AtomicBool::new(false);
static NOW: RwLock<Option<Arc<Words>>> = RwLock::new(None);

/// Shows the interface in `words` from the next frame on. None is English.
pub fn set(words: Option<Words>) {
    let words = words.filter(|w| !w.is_empty()).map(Arc::new);
    ON.store(words.is_some(), Ordering::Relaxed);
    *NOW.write().unwrap_or_else(PoisonError::into_inner) = words;
}

/// Whether another language than English is shown.
pub fn is_on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// What to show for the English words `s`.
pub fn tr(s: &str) -> Cow<'_, str> {
    // English is one look at a flag.
    if !ON.load(Ordering::Relaxed) || !s.bytes().any(|b| b.is_ascii_alphabetic()) {
        return Cow::Borrowed(s);
    }
    let now = NOW.read().unwrap_or_else(PoisonError::into_inner).clone();
    match now.and_then(|w| w.get(s)) {
        Some(t) => Cow::Owned(t),
        None => Cow::Borrowed(s),
    }
}

/// The languages that come with the program: code, what it is called, its list.
const OWN: &[(&str, &str, &str)] = &[(
    "es",
    "Espa\u{f1}ol (beta)",
    include_str!("../../languages/es.json"),
)];

/// What a language is called in the list of them. One that somebody added is called by its code.
pub fn name_of(code: &str) -> String {
    if code == "en" {
        return "English".into();
    }
    let own = OWN.iter().find(|l| l.0 == code);
    own.map_or(code, |l| l.1).to_string()
}

fn file_in(settings: &Path, code: &str) -> std::path::PathBuf {
    settings.join("languages").join(format!("{code}.json"))
}

fn is_code(code: &str) -> bool {
    (2..=12).contains(&code.len()) && code.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
}

/// The languages to choose from: English, those that come with the program, and those with a file
/// in the settings folder.
pub fn all(settings: Option<&Path>) -> Vec<String> {
    let mut list: Vec<String> = vec!["en".into()];
    list.extend(OWN.iter().map(|l| l.0.to_string()));
    let files = settings.and_then(|s| std::fs::read_dir(s.join("languages")).ok());
    let mut more: Vec<String> = files
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| Some(f.file_name().to_str()?.strip_suffix(".json")?.to_string()))
        .filter(|c| is_code(c) && !list.contains(c))
        .collect();
    more.sort();
    list.extend(more);
    list
}

/// The words of a language. A file in the settings folder adds to those that come with the program
/// and stands before them, so a translator sees a change without building anything.
pub fn read(settings: Option<&Path>, code: &str) -> Result<Words, String> {
    if !is_code(code) {
        return Err("that is not the name of a language".into());
    }
    let own = OWN.iter().find(|l| l.0 == code);
    let mut list: BTreeMap<String, String> = match own {
        Some(l) => serde_json::from_str(l.2).map_err(|e| e.to_string())?,
        None => BTreeMap::new(),
    };
    let file = settings.map(|s| file_in(s, code)).filter(|f| f.is_file());
    match file {
        Some(file) => {
            let said = |e: String| format!("{}: {e}", file.display());
            let text = std::fs::read_to_string(&file).map_err(|e| said(e.to_string()))?;
            let more: BTreeMap<String, String> =
                serde_json::from_str(&text).map_err(|e| said(e.to_string()))?;
            list.extend(more.into_iter().filter(|(_, to)| !to.trim().is_empty()));
        }
        None if own.is_none() => return Err(format!("there is no file for {code}")),
        None => {}
    }
    Ok(Words::of(list))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(list: &[(&str, &str)]) -> Words {
        Words::of(
            list.iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect(),
        )
    }

    #[test]
    fn words_are_found_with_their_marks_and_the_rest_stays_english() {
        let w = words(&[("Save", "Guardar"), ("Track", "Pista"), ("Cut", "")]);
        assert_eq!(w.get("Save").as_deref(), Some("Guardar"));
        assert_eq!(w.get("Save...").as_deref(), Some("Guardar..."));
        assert_eq!(w.get("Track:").as_deref(), Some("Pista:"));
        assert_eq!(w.get("Cut"), None, "not translated yet");
        assert_eq!(w.get("Saved"), None);
    }

    #[test]
    fn what_stands_in_a_phrase_is_carried_over() {
        let w = words(&[
            ("Remove Checked ({})", "Quitar marcados ({})"),
            ("{} files", "{} archivos"),
            ("{} files and {} folders", "{} archivos y {} carpetas"),
            ("Saved {}", "{} guardado {}"),
            ("{}", "x {}"),
        ]);
        assert_eq!(
            w.get("Remove Checked (3)").as_deref(),
            Some("Quitar marcados (3)")
        );
        assert_eq!(w.get("6 files").as_deref(), Some("6 archivos"));
        let both = w.get("2 files and 1 folders");
        assert_eq!(both.as_deref(), Some("2 archivos y 1 carpetas"));
        assert_eq!(w.get("Saved a.wav"), None, "its places do not match");
        assert_eq!(w.get("a.wav"), None, "a place alone is no phrase");
        assert_eq!(w.get(" files"), None);
    }

    #[test]
    fn spanish_comes_with_the_program() {
        assert_eq!(all(None), ["en", "es"]);
        assert_eq!(name_of("en"), "English");
        let list: BTreeMap<String, String> = serde_json::from_str(OWN[0].2).unwrap();
        for (en, to) in list.iter().filter(|(_, to)| !to.is_empty()) {
            assert_eq!(pieces(en).len(), pieces(to).len(), "{en}");
        }
        let es = read(None, "es").unwrap();
        assert_eq!(es.get("Save").as_deref(), Some("Guardar"));
        assert_eq!(es.get("Save"), es.get("Save"), "the same the second time");
        assert_eq!(es.get("Split at 0:12").as_deref(), Some("Dividir en 0:12"));
    }

    #[test]
    fn a_file_of_ones_own_stands_before_what_comes_with_the_program() {
        let dir = std::env::temp_dir().join(format!("aae-lang-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("languages")).unwrap();
        let put = |n: &str, t: &str| std::fs::write(dir.join("languages").join(n), t).unwrap();
        put("es.json", r#"{"Save": "Grabar", "Cut": ""}"#);
        put("pt-BR.json", r#"{"Save": "Salvar"}"#);
        put("not a language.json", "{}");
        assert_eq!(all(Some(&dir)), ["en", "es", "pt-BR"]);
        let es = read(Some(&dir), "es").unwrap();
        assert_eq!(es.get("Save").as_deref(), Some("Grabar"));
        assert_eq!(es.get("Cut").as_deref(), Some("Cortar"));
        let pt = read(Some(&dir), "pt-BR").unwrap();
        assert_eq!(pt.get("Save").as_deref(), Some("Salvar"));
        assert!(read(Some(&dir), "de").is_err());
        assert!(read(Some(&dir), "../es").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
