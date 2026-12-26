// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Settings pages that show what is on this computer: the shared Network Library, the cache,
//! backups and the Music Remover models, and theme files. All on real folders.
#![cfg(feature = "media")]

use std::path::{Path, PathBuf};

use aae_native_ui::library::network;
use aae_native_ui::live_pages::Want;
use aae_native_ui::shell::{Scene, View};
use egui::Pos2;
use serde_json::{json, Value};

const W: f32 = 1600.0;
const H: f32 = 900.0;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("aae-pages-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("own")).unwrap();
        Self(dir)
    }

    fn sub(&self, name: &str) -> PathBuf {
        let dir = self.0.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn saved(&self) -> Value {
        let own = self.0.join("own");
        let all = aae_native_ui::session::preferences::load_preferences(&own);
        serde_json::to_value(all).unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn open(dir: &Folder, page: &str) -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.settings_dir = Some(dir.0.join("own"));
    v.choose("Edit > Settings > Autosave", W, H);
    button(&mut v, page);
    v.wait_pages();
    v
}

/// Presses a button of the dialog around the page.
fn button(v: &mut View, label: &str) {
    let (d, _) = v.dialog_shown(W, H).unwrap();
    let at = d.ops.iter().find_map(|o| match o {
        aae_native_ui::dialogs::Op::Button {
            x,
            y,
            w,
            h,
            label: l,
            ..
        } if l == label && *y < 5000.0 => Some(Pos2::new(x + w / 2.0, y + h / 2.0)),
        _ => None,
    });
    v.click(W, H, at.unwrap_or_else(|| panic!("no button {label}")));
}

/// Presses the thing on the page that asks for `act`, turning the wheel until it shows.
fn press(v: &mut View, act: &str) {
    for _ in 0..60 {
        let (form, a) = v.live_page(W, H).unwrap();
        let mut y = a.min.y + 1.0;
        while y < a.max.y {
            let mut x = a.min.x + 1.0;
            while x < a.max.x {
                let at = Pos2::new(x, y);
                if form.hit(at).as_deref() == Some(act) {
                    v.click(W, H, at);
                    v.wait_pages();
                    return;
                }
                x += 6.0;
            }
            y += 5.0;
        }
        v.wheel(W, H, a.center(), -3.0);
    }
    panic!("nothing asks for {act}");
}

fn pick(v: &mut View, path: &Path) {
    let want = v.pages.want.take().expect("a file or folder is asked for");
    v.page_picked(want, path);
    v.wait_pages();
}

fn shot(v: &View, name: &str) {
    if let Ok(to) = std::env::var("SHOT") {
        let img = aae_native_ui::render_view(1600, 900, 1.0, v);
        std::fs::write(
            Path::new(&to).join(format!("{name}.png")),
            aae_native_ui::encode_png(1600, 900, &img.to_rgba()),
        )
        .unwrap();
    }
}

#[test]
fn the_network_library_is_made_connected_left_and_restored() {
    let dir = Folder::new("net");
    let shared = dir.sub("shared");
    let mut v = open(&dir, "Network Library");
    shot(&v, "page-net-none");
    press(&mut v, "words:net-name");
    v.type_text("GCRN Shared");
    press(&mut v, "net:create");
    assert_eq!(v.pages.want, Some(Want::CreateFolder));
    pick(&mut v, &shared);
    shot(&v, "page-net");
    assert_eq!(network::scan(&shared).unwrap().library.name, "GCRN Shared");
    press(&mut v, "check:networkLibraryReadOnly");
    button(&mut v, "OK");
    let app = &dir.saved()["app.settings"];
    assert_eq!(app["networkLibraryPath"], json!(shared.to_string_lossy()));
    assert_eq!(app["networkLibraryReadOnly"], false);
    // The Libraries panel goes by it at once.
    assert_eq!(v.libs.network.as_deref(), Some(shared.as_path()));

    // Exported, and brought back into another folder.
    let file = dir.0.join("all.aaelib");
    network::export(&shared, &file, |_, _| {}).unwrap();
    let other = dir.sub("other");
    let mut v = open(&dir, "Network Library");
    press(&mut v, "net:restore");
    pick(&mut v, &file);
    assert_eq!(v.pages.want, Some(Want::RestoreInto(file)));
    pick(&mut v, &other);
    assert_eq!(network::scan(&other).unwrap().library.name, "GCRN Shared");
    // Cancel keeps the one before.
    button(&mut v, "Cancel");
    assert_eq!(
        dir.saved()["app.settings"]["networkLibraryPath"],
        json!(shared.to_string_lossy())
    );
    let mut v = open(&dir, "Network Library");
    press(&mut v, "net:off");
    button(&mut v, "OK");
    assert_eq!(v.libs.network, None);
}

#[test]
fn the_cache_page_measures_clears_and_moves_it() {
    let dir = Folder::new("cache");
    let cache = dir.sub("cache");
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(600);
    for (sub, name, size) in [
        ("peaks", "a.alpk", 2048),
        ("spectral", "b.wav", 3 << 20),
        ("recordings", "take.wav", 100),
    ] {
        let d = dir.sub(&format!("cache/{sub}"));
        std::fs::write(d.join(name), vec![0u8; size]).unwrap();
        let f = std::fs::File::options().write(true).open(d.join(name));
        f.unwrap().set_modified(old).unwrap();
    }
    let kept = dir.0.join("own/cache-folder.txt");
    std::fs::write(&kept, &*cache.to_string_lossy()).unwrap();
    let mut v = open(&dir, "Cache and Files");
    shot(&v, "page-cache");
    press(&mut v, "cache:peaks");
    assert!(!cache.join("peaks").exists());
    assert!(cache.join("spectral/b.wav").exists());
    // Asked twice before anything that can lose work goes.
    press(&mut v, "cache:all");
    assert!(cache.join("recordings/take.wav").exists());
    press(&mut v, "cache:all");
    assert!(!cache.join("recordings/take.wav").exists());
    assert!(!cache.join("spectral/b.wav").exists());

    press(&mut v, "list:limits");
    let (_, from, rows) = v.small.list.clone().unwrap();
    assert_eq!(rows.len(), 7);
    let r = aae_native_ui::small_panels::list_box(from, rows.len(), H);
    v.click(
        W,
        H,
        Pos2::new(r.center().x, r.min.y + r.height() * 2.5 / 7.0),
    );
    press(&mut v, "check:cleanCacheOnClose");
    let to = dir.sub("elsewhere");
    press(&mut v, "cache:folder");
    pick(&mut v, &to);
    assert_eq!(
        std::fs::read_to_string(&kept).unwrap(),
        to.to_string_lossy()
    );
    press(&mut v, "cache:default");
    assert!(!kept.exists());
    button(&mut v, "OK");
    let app = &dir.saved()["app.settings"];
    assert_eq!(app["cacheLimitMb"], 1024);
    assert_eq!(app["cleanCacheOnClose"], false);
}

#[test]
fn a_backup_is_made_looked_into_and_brought_back() {
    let dir = Folder::new("backup");
    let own = dir.0.join("own");
    std::fs::write(own.join("keymap.alkeys"), "{\"a\":1}").unwrap();
    let mut v = open(&dir, "Backup and Restore");
    press(&mut v, "backup:now");
    shot(&v, "page-backup");
    let file = dir.0.join("mine.aaebackup");
    press(&mut v, "backup:export");
    pick(&mut v, &file);
    assert!(file.exists());

    std::fs::write(own.join("keymap.alkeys"), "{\"a\":2}").unwrap();
    press(&mut v, "backup:import");
    pick(&mut v, &file);
    shot(&v, "page-backup-in");
    press(&mut v, "backup:replace");
    press(&mut v, "backup:bring");
    let now = std::fs::read_to_string(own.join("keymap.alkeys")).unwrap();
    assert!(now.contains('1'), "{now}");
    // What was there before was set aside first.
    let kept = std::fs::read_dir(own.join("Backups")).unwrap().count();
    assert_eq!(kept, 2);

    press(&mut v, "words:keep");
    v.type_text("3");
    let to = dir.sub("sync");
    press(&mut v, "backup:sync");
    pick(&mut v, &to);
    let o = aae_native_ui::backup::load_options(&own);
    assert_eq!(o.keep, 3);
    assert_eq!(o.sync_folder.as_deref(), Some(&*to.to_string_lossy()));
    press(&mut v, "backup:sync-off");
    assert_eq!(aae_native_ui::backup::load_options(&own).sync_folder, None);
}

#[test]
fn a_theme_goes_to_a_file_and_comes_back() {
    let dir = Folder::new("theme");
    let mut v = open(&dir, "Appearance");
    let file = dir.0.join("mine.aaetheme");
    std::fs::write(
        &file,
        r##"{"format":"altaudio.theme","schema_version":1,"base":"light",
            "colors":{"wave":"#AA00FF","playhead":"red; x","spectrumScheme":"aae"}}"##,
    )
    .unwrap();
    press(&mut v, "look:import");
    pick(&mut v, &file);
    let out = dir.0.join("out.aaetheme");
    press(&mut v, "look:export");
    pick(&mut v, &out);
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(saved["base"], "light");
    assert_eq!(saved["colors"]["wave"], "#aa00ff");
    assert_eq!(saved["colors"]["playhead"], "");
    button(&mut v, "OK");
    let app = &dir.saved()["app.settings"];
    assert_eq!(app["theme"], "light");
    assert_eq!(app["colors"]["wave"], "#aa00ff");
}

#[test]
fn the_music_remover_page_says_what_is_in_place() {
    let dir = Folder::new("models");
    let v = open(&dir, "Music Remover");
    shot(&v, "page-models");
    assert!(v.live_page(W, H).is_some());
}

#[test]
fn a_colour_is_picked_typed_and_put_back() {
    let dir = Folder::new("colours");
    let mut v = open(&dir, "Appearance");
    let wave = |v: &View| v.settings_draft.as_ref().unwrap()["app"]["colors"]["wave"].clone();
    press(&mut v, "look:pick:0");
    press(&mut v, "look:to:#000000");
    assert_eq!(wave(&v), "#000000");
    press(&mut v, "words:colour");
    v.type_text("7FA7D9");
    press(&mut v, "look:done");
    assert_eq!(wave(&v), "#7fa7d9");
    press(&mut v, "look:theme:wave");
    assert_eq!(wave(&v), "");
}
