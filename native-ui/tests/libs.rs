// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Libraries panel on real folders: making, filling and arranging libraries, their bins, tags
//! and colors, undo, the list of libraries, dragging, and the shared Network Library.
#![cfg(feature = "media")]

use std::path::{Path, PathBuf};

use aae_native_ui::keys::Press;
use aae_native_ui::libs::{Known, Want, ID};
use aae_native_ui::shell::{layout, Scene, View};
use egui::{Pos2, Rect};
use serde_json::Value;

const W: f32 = 1600.0;
const H: f32 = 900.0;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("aae-libs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn wav(&self, name: &str, seconds: u32, level: i16) -> PathBuf {
        let path = self.0.join(name);
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 8000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(&path, spec).unwrap();
        for i in 0..seconds * 8000 {
            w.write_sample((i % 100) as i16 * level).unwrap();
        }
        w.finalize().unwrap();
        path
    }

    fn png(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        let red = image::Rgb([180, 40, 40]);
        image::RgbImage::from_pixel(64, 32, red)
            .save(&path)
            .unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn view() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v
}

/// A library with the starter bins and three items: two audio files and a picture.
fn filled(dir: &Folder) -> View {
    let mut v = view();
    v.new_library("My Show", Some(&dir.0));
    let files = [
        dir.wav("bed.wav", 2, 100),
        dir.wav("Promo 10.wav", 75, 50),
        dir.png("art.png"),
    ];
    v.add_to_library(&files, None);
    v
}

fn lib(v: &View) -> &Value {
    &v.libs.shown().unwrap().lib
}

fn names(v: &View) -> Vec<&str> {
    let all = lib(v)["items"].as_array().unwrap();
    all.iter().map(|i| i["name"].as_str().unwrap()).collect()
}

fn id_of(v: &View, name: &str) -> String {
    let all = lib(v)["items"].as_array().unwrap();
    let i = all.iter().find(|i| i["name"] == name).unwrap();
    i["id"].as_str().unwrap().into()
}

fn bin(v: &View, name: &str) -> (String, usize) {
    let all = lib(v)["collections"].as_array().unwrap();
    let c = all.iter().find(|c| c["name"] == name).unwrap();
    (
        c["id"].as_str().unwrap().into(),
        c["items"].as_array().unwrap().len(),
    )
}

/// Where the thing that asks for `act` is.
fn place(v: &mut View, act: &str) -> Pos2 {
    let rect = v.dock.rect(W, H, ID);
    v.small.scroll.remove("libraries-details");
    let look = |v: &View| seek(&v.small_form(ID, rect), rect, act);
    if let Some(at) = look(v) {
        return at;
    }
    // Further down in the details.
    v.wheel(W, H, Pos2::new(rect.center().x, rect.max.y - 8.0), -200.0);
    if let Some(at) = look(v) {
        return at;
    }
    // Or further down in the list, no further than it has to go, or up again.
    v.small.scroll.remove("libraries-details");
    for lines in [-0.5, 0.5] {
        for _ in 0..60 {
            v.wheel(W, H, Pos2::new(rect.center().x, rect.min.y + 120.0), lines);
            if let Some(at) = look(v) {
                return at;
            }
        }
    }
    panic!("nothing asks for {act}")
}

fn seek(form: &aae_native_ui::form::Form, rect: Rect, act: &str) -> Option<Pos2> {
    let mut y = rect.min.y + 24.0;
    while y < rect.max.y {
        let mut x = rect.min.x + 1.0;
        while x < rect.max.x {
            if form.hit(Pos2::new(x, y)).as_deref() == Some(act) {
                let mid = form
                    .under(Pos2::new(x, y))
                    .unwrap_or(Rect::NOTHING)
                    .center();
                // The middle of one that is cut off may not show.
                let shows = form.hit(mid).as_deref() == Some(act);
                return Some(if shows { mid } else { Pos2::new(x, y) });
            }
            x += 4.0;
        }
        y += 4.0;
    }
    None
}

fn row(v: &mut View, name: &str) -> Pos2 {
    // As far down as it goes: what is new is under every bin.
    let list = v.dock.rect(W, H, ID).min + egui::vec2(100.0, 100.0);
    v.wheel(W, H, list, -200.0);
    let act = format!("lib:row:{}", id_of(v, name));
    place(v, &act)
}

fn click(v: &mut View, at: Pos2) {
    v.click(W, H, at);
    v.pointer_dragged(W, H, at);
    v.released();
}

fn press(v: &mut View, act: &str) {
    let at = place(v, act);
    click(v, at);
}

fn drag(v: &mut View, from: Pos2, to: Pos2) {
    v.click(W, H, from);
    v.pointer_dragged(W, H, from.lerp(to, 0.5));
    v.pointer_dragged(W, H, to);
    v.released();
}

fn pick(v: &mut View, label: &str) {
    let open = v.context.clone().expect("a menu is open");
    let b = open
        .row_named(label, W, H)
        .unwrap_or_else(|| panic!("no row {label}"));
    click(v, b.center());
}

fn write(v: &mut View, act: &str, text: &str) {
    press(v, act);
    v.small.typing.as_mut().expect("a field is open").2 = text.into();
    v.small_commit();
}

fn key(v: &mut View, key: &str) {
    let press = Press {
        key: key.into(),
        ..Default::default()
    };
    v.key_pressed(&press, W, H);
}

#[test]
fn a_library_is_made_filled_and_reopened() {
    let dir = Folder::new("made");
    let mut v = filled(&dir);
    assert_eq!(names(&v), ["bed", "Promo 10", "art"]);
    assert_eq!(lib(&v)["collections"].as_array().unwrap().len(), 7);
    let home = v.libs.active.clone().unwrap();
    assert!(home.ends_with("My Show") && home.join("library.json").is_file());

    // Undo takes the files off the list on disk too, and redo puts them back.
    assert_eq!(v.undo().as_deref(), Some("Add 3 to Library"));
    assert!(names(&v).is_empty());
    let mut other = view();
    other.open_library(&home);
    assert!(names(&other).is_empty());
    v.redo();
    let mut other = view();
    // A folder that holds one library opens it.
    other.open_library(&dir.0);
    assert_eq!(names(&other), ["bed", "Promo 10", "art"]);
}

#[test]
fn the_start_buttons_ask_for_what_they_say() {
    let mut v = view();
    press(&mut v, "lib:open");
    assert_eq!(v.libs.want.take(), Some(Want::Open));
    press(&mut v, "lib:find");
    assert_eq!(v.libs.want.take(), Some(Want::Find));
    press(&mut v, "lib:new");
    assert_eq!(v.dialog.as_deref(), Some("prompt:library:new"));
}

#[test]
fn bins_open_and_take_items_dropped_on_them() {
    let dir = Folder::new("bins");
    let mut v = filled(&dir);
    let (ads, _) = bin(&v, "Ads");
    // Everything new is under Unsorted, which starts folded like every section.
    press(&mut v, "lib:fold:unsorted");
    v.libs.selected.clear();
    let bed = id_of(&v, "bed");
    let from = place(&mut v, &format!("lib:row:{bed}"));
    let to = place(&mut v, &format!("lib:fold:{ads}"));
    drag(&mut v, from, to);
    assert_eq!(bin(&v, "Ads").1, 1);
    assert_eq!(v.chosen.as_deref(), Some("Added 1 item to Ads."));
    assert_eq!(v.undo().as_deref(), Some("Add to Bin"));
    assert_eq!(bin(&v, "Ads").1, 0);

    // The right-click menu of a bin.
    let at = place(&mut v, &format!("lib:fold:{ads}"));
    v.right_click(W, H, at);
    pick(&mut v, "Move Up");
    assert_eq!(lib(&v)["collections"][0]["name"], "Ads");
    let at = place(&mut v, &format!("lib:fold:{ads}"));
    v.right_click(W, H, at);
    pick(&mut v, "Bin Color...");
    v.modal_act("swatch:--clip-6");
    assert_eq!(lib(&v)["collections"][0]["color"], "--clip-6");
    let at = place(&mut v, &format!("lib:fold:{ads}"));
    v.right_click(W, H, at);
    pick(&mut v, "Delete Bin");
    assert_eq!(lib(&v)["collections"].as_array().unwrap().len(), 6);
}

#[test]
fn items_are_picked_searched_changed_and_removed() {
    let dir = Folder::new("items");
    let mut v = filled(&dir);
    press(&mut v, "lib:fold:unsorted");
    v.libs.selected.clear();
    let (bed, promo) = (id_of(&v, "bed"), id_of(&v, "Promo 10"));
    press(&mut v, &format!("lib:row:{bed}"));
    assert_eq!(v.libs.selected, [bed.as_str()]);
    write(&mut v, "number:name", "Morning bed");
    write(&mut v, "number:tags", "loop, warm");
    write(&mut v, "number:notes", "From the 2024 set");
    let it = &lib(&v)["items"][0];
    assert_eq!(it["name"], "Morning bed");
    assert_eq!(it["tags"], serde_json::json!(["loop", "warm"]));
    press(&mut v, "lib:color:--clip-3");
    assert_eq!(lib(&v)["items"][0]["color"], "--clip-3");
    let (beds, _) = bin(&v, "Music Beds");
    press(&mut v, &format!("lib:in-bin:{beds}"));
    assert_eq!(bin(&v, "Music Beds").1, 1);

    // Search looks at names, tags and notes, and opens every section.
    write(&mut v, "number:query", "warm 2024");
    let (sections, folded) = v.libs.sections(&v.libs.query);
    assert!(folded.is_empty());
    assert_eq!(sections.iter().map(|s| s.items.len()).sum::<usize>(), 1);
    write(&mut v, "number:query", "");

    // Several at once.
    v.libs.selected.clear();
    press(&mut v, &format!("lib:row:{promo}"));
    v.ctrl = true;
    v.libs.selected.push(bed.clone());
    v.ctrl = false;
    write(&mut v, "number:tags-add", "2025, Loop");
    assert_eq!(
        lib(&v)["items"][0]["tags"],
        serde_json::json!(["loop", "warm", "2025"])
    );
    assert_eq!(
        lib(&v)["items"][1]["tags"],
        serde_json::json!(["2025", "Loop"])
    );
    write(&mut v, "number:tags-remove", "LOOP");
    assert_eq!(lib(&v)["items"][1]["tags"], serde_json::json!(["2025"]));
    key(&mut v, "Delete");
    assert_eq!(names(&v), ["art"]);
    assert_eq!(bin(&v, "Music Beds").1, 0);
    v.undo();
    assert_eq!(names(&v).len(), 3);
}

#[test]
fn the_view_menus_sort_group_and_filter() {
    let dir = Folder::new("view");
    let mut v = filled(&dir);
    press(&mut v, "lib:group-menu");
    pick(&mut v, "Type");
    let (sections, _) = v.libs.sections("");
    assert_eq!(sections[1].name, "Pictures");
    press(&mut v, "lib:filter-menu");
    pick(&mut v, "Audio Only");
    press(&mut v, "lib:sort-menu");
    pick(&mut v, "Name");
    press(&mut v, "lib:group-menu");
    pick(&mut v, "None");
    let (sections, _) = v.libs.sections("");
    let shown: Vec<&str> = sections[0].items.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(shown, ["bed", "Promo 10"]);
    press(&mut v, "lib:tiles");
    assert_eq!(v.libs.view.view, "grid");
    let bed = id_of(&v, "bed");
    press(&mut v, &format!("lib:play:{bed}"));
    let (heard, _) = v.drive.want_preview.take().unwrap().unwrap();
    assert!(heard.ends_with("bed.wav"));
}

#[test]
fn items_go_where_they_are_let_go_and_the_keys_work() {
    let dir = Folder::new("drop");
    let mut v = filled(&dir);
    press(&mut v, "lib:fold:unsorted");
    v.libs.selected.clear();
    let bed = row(&mut v, "bed");
    let lane = layout(W, H).editor.center();
    drag(&mut v, bed, lane);
    let Some(Want::Drop(files, at)) = v.libs.want.take() else {
        panic!("nothing was dropped");
    };
    assert!(files[0].ends_with("bed.wav") && at == lane);
    let bed = row(&mut v, "bed");
    drag(&mut v, bed, layout(W, H).files.center());
    assert_eq!(v.drive.import.len(), 1);
    v.drive.import.clear();
    key(&mut v, "ArrowDown");
    assert_eq!(v.libs.selected, [id_of(&v, "Promo 10")]);
    key(&mut v, "Enter");
    assert!(v.drive.import[0].ends_with("Promo 10.wav"));
    // Files dropped from outside on a bin's name go in the bin.
    let (ads, _) = bin(&v, "Ads");
    let new = dir.wav("ad.wav", 1, 10);
    v.small.scroll.clear();
    let at = place(&mut v, &format!("lib:fold:{ads}"));
    assert!(v.library_drop(&[new], at));
    assert_eq!(bin(&v, "Ads").1, 1);
}

#[test]
fn libraries_are_listed_found_moved_and_forgotten() {
    let dir = Folder::new("list");
    let mut v = view();
    v.new_library("One", Some(&dir.0));
    v.new_library("Two", Some(&dir.0));
    let (one, two) = (dir.0.join("One"), dir.0.join("Two"));
    assert_eq!(v.libs.active, Some(two.clone()));
    press(&mut v, "lib:libraries");
    pick(&mut v, "One");
    assert_eq!(v.libs.active, Some(one.clone()));

    let packed = aae_native_ui::libs::pack_list(&v.libs.known);
    let mut other = view();
    other.import_library_list(&packed);
    assert_eq!(
        other.chosen.as_deref(),
        Some("Added 2 libraries to your list.")
    );
    other.import_library_list("{}");
    assert_eq!(
        other.chosen.as_deref(),
        Some("That file is not an Altered Audio library list.")
    );
    let mut other = view();
    other.find_libraries(&dir.0);
    assert_eq!(other.libs.known.len(), 2);

    // One that moved is asked for, and found where it is now.
    std::fs::rename(&two, dir.0.join("Moved")).unwrap();
    press(&mut other, "lib:known:1");
    assert!(other
        .dialog
        .as_deref()
        .unwrap()
        .starts_with("ask:library:locate"));
    other.locate_library(&two.to_string_lossy(), &dir.0.join("Moved"));
    let dirs: Vec<&str> = other
        .libs
        .known
        .iter()
        .map(|k: &Known| k.dir.as_str())
        .collect();
    assert!(dirs.len() == 2 && dirs.iter().any(|d| Path::new(d).ends_with("Moved")));

    v.libs.forget(&one);
    assert!(v.libs.known.iter().all(|k| k.name != "One") && one.is_dir());
}

#[test]
fn the_network_library_is_read_shared_to_and_copied_from() {
    use aae_native_ui::library::network;
    let dir = Folder::new("network");
    let shared = dir.0.join("Shared");
    network::create(&shared, "Network").unwrap();
    let mut v = filled(&dir);
    v.libs.network = Some(shared.clone());
    let home = v.libs.active.clone().unwrap();
    v.libs.selected = vec![id_of(&v, "bed")];
    let at = place(&mut v, "lib:menu");
    click(&mut v, at);
    pick(&mut v, "Add to Network Library");
    assert!(
        v.chosen.as_deref().unwrap().starts_with("Added 1 item to"),
        "{:?}",
        v.chosen
    );

    press(&mut v, "lib:libraries");
    pick(&mut v, "Open Network Library");
    assert_eq!(names(&v), ["bed"]);
    let bed = id_of(&v, "bed");
    v.libs.selected = vec![bed];
    key(&mut v, "Delete");
    assert_eq!(names(&v), ["bed"], "it is read only");
    let at = place(&mut v, "lib:menu");
    click(&mut v, at);
    pick(&mut v, "Copy to My Show");
    assert_eq!(v.libs.active, Some(home));
    assert_eq!(names(&v).len(), 4);
    assert!(lib(&v)["items"][3]["origin"]["hash"].is_string());
    // It is a copy now: nothing newer, and no bins to pull.
    for (row, said) in [
        ("Update from Network Library...", "is up to date"),
        ("Pull from Network Library...", "has no bins yet"),
    ] {
        let at = place(&mut v, "lib:menu");
        click(&mut v, at);
        pick(&mut v, row);
        let words = v.modal_placed(1600.0, 900.0).expect(row).body.words();
        assert!(words.join(" ").contains(said), "{words:?}");
        v.close_modal();
    }
}

#[test]
fn only_the_ticked_shared_bins_are_copied() {
    use aae_native_ui::shared_box::{Goes, Line, Shared};
    let dir = Folder::new("ticks");
    let mut v = filled(&dir);
    let line = |name: &str, ids: &[&str]| Line {
        name: name.into(),
        note: String::new(),
        on: false,
        goes: Goes::Items(ids.iter().map(|i| serde_json::json!({ "id": i })).collect()),
    };
    let all = [("Beds", &["a", "b"][..]), ("Old", &[]), ("Promos", &["b"])];
    v.open_shared(Shared {
        into: Some((dir.0.clone(), "My Show".into())),
        lines: all.iter().map(|(n, i)| line(n, i)).collect(),
    });
    let feet = |v: &View| {
        let p = v.modal_placed(1600.0, 900.0).unwrap();
        p.feet
            .buttons()
            .iter()
            .map(|b| b.0.clone())
            .collect::<Vec<_>>()
    };
    assert!(!feet(&v).iter().any(|b| b.starts_with("Copy")));
    v.modal_act("tick:0");
    v.modal_act("tick:1");
    v.modal_act("tick:2");
    // The one in two bins is copied once, and a bin with nothing new cannot be ticked.
    assert!(feet(&v).contains(&"Copy 2".to_string()), "{:?}", feet(&v));
}

#[test]
fn what_the_panel_remembers_comes_back() {
    let dir = Folder::new("kept");
    let settings = dir.0.join("settings");
    std::fs::create_dir_all(&settings).unwrap();
    let mut v = filled(&dir);
    v.settings_dir = Some(settings.clone());
    press(&mut v, "lib:tiles");
    v.libraries_tick();
    let mut later = view();
    later.load_choices(&settings);
    assert_eq!(names(&later).len(), 3);
    assert_eq!(later.libs.view.view, "grid");
}

#[test]
fn it_is_drawn() {
    let dir = Folder::new("drawn");
    let mut v = filled(&dir);
    let ids: Vec<String> = v.libs.selected.clone();
    let (beds, _) = bin(&v, "Music Beds");
    press(&mut v, &format!("lib:fold:{beds}"));
    v.libs.selected = vec![ids[0].clone(), ids[2].clone()];
    let at = place(&mut v, "lib:menu");
    click(&mut v, at);
    pick(&mut v, "New Bin from Selection...");
    v.dialog = None;
    let at = place(&mut v, "lib:fold:unsorted");
    click(&mut v, at);
    v.libs.selected = vec![ids[0].clone()];
    write(&mut v, "number:tags", "loop, warm");
    press(&mut v, &format!("lib:in-bin:{beds}"));
    v.libs.selected.clear();
    let list = v.dock.rect(W, H, ID).center();
    v.wheel(W, H, list, -200.0);
    // The pictures are read off the thread: the first drawing asks for them.
    let draw = |v: &View| aae_native_ui::render_view(1600, 900, 1.0, v).to_rgba();
    let red = |all: &[u8]| all.chunks(4).filter(|p| p[..3] == [180, 40, 40]).count();
    let mut seen = draw(&v);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while red(&seen) < 200 && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(50));
        seen = draw(&v);
    }
    assert!(red(&seen) >= 200, "the picture never showed");
    if let Ok(dir) = std::env::var("SHOT") {
        let shot = |all: &[u8], name: &str| {
            let png = aae_native_ui::encode_png(1600, 900, all);
            std::fs::write(Path::new(&dir).join(name), png).unwrap();
        };
        shot(&seen, "libs-list.png");
        press(&mut v, "lib:tiles");
        v.wheel(W, H, list, -200.0);
        shot(&draw(&v), "libs-tiles.png");
    }
}

#[test]
fn a_picture_dropped_on_the_librarys_own_picture_takes_its_place() {
    let dir = Folder::new("art");
    let mut v = filled(&dir);
    let at = place(&mut v, "lib:art");
    let items = |v: &View| {
        v.libs.shown().unwrap().lib["items"]
            .as_array()
            .unwrap()
            .len()
    };
    let cover = |v: &View| {
        v.libs.shown().unwrap().lib["cover"]
            .as_str()
            .map(String::from)
    };
    let had = items(&v);
    // Something that is no picture changes nothing and says why.
    assert!(v.library_drop(&[dir.wav("no.wav", 1, 5)], at));
    assert_eq!((items(&v), cover(&v)), (had, None));
    assert!(v
        .chosen
        .as_deref()
        .is_some_and(|c| c.contains("PNG or JPEG")));
    // A picture is copied in and shown, as one step.
    assert!(v.library_drop(&[dir.png("new.png")], at));
    assert_eq!(items(&v), had + 1);
    let now = cover(&v).expect("it has a picture");
    let of = v.libs.shown().unwrap().lib["items"][had]["id"].clone();
    assert_eq!(of.as_str(), Some(now.as_str()));
    v.undo();
    assert_eq!((items(&v), cover(&v)), (had, None));
    // Elsewhere on the panel it is only added.
    let b = v.dock.rect(W, H, ID);
    let low = Pos2::new(b.center().x, b.max.y - 60.0);
    assert!(v.library_drop(&[dir.png("other.png")], low));
    assert_eq!((items(&v), cover(&v)), (had + 1, None));
    // A press asks what to do with it.
    click(&mut v, at);
    let rows = v.context.as_ref().expect("a menu").rows.clone();
    let labels: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(labels[0], "Choose Picture...");
    assert!(labels.contains(&"Show Color..."));
}

#[test]
fn tiles_open_the_bins_that_have_something_when_all_are_shut() {
    let dir = Folder::new("tiles");
    let mut v = filled(&dir);
    let shut = |v: &View| {
        let (sections, folded) = v.libs.sections("");
        let full = sections.iter().filter(|s| !s.items.is_empty());
        full.map(|s| folded.contains(&s.id)).collect::<Vec<_>>()
    };
    v.libs.view.open.clear();
    assert!(shut(&v).iter().all(|s| *s), "{:?}", shut(&v));
    press(&mut v, "lib:tiles");
    assert_eq!(v.libs.view.view, "grid");
    assert!(shut(&v).iter().all(|s| !*s));
}
