# Document review for 0.80.0 (full)

Done ahead of time on 2026-12-31, against 0.76.4 and `docs/doc-review-checklist.md`. What ships between now and 0.80 is checked again for that release.

## Fixed in this review

- **User Guide, menu places.** Twelve places it sent people to were not there under that name (tracks are under Multitrack > Tracks > Add Track, snapping under Edit > Snapping, and so on). A test now looks for every place the guide and the welcome name in the real menus (`native-ui/tests/guide_places.rs`).
- **User Guide, facts.** Remove Music has a built-in model and is not only for Windows; HE-AAC plays with its high band; `.dawproject`, `.aaf` and `.ses` sessions open; Clean Up and Video Edit are workspaces; Linux shows video with the built-in decoder; Mixdown Into Video is not only for Windows; the line that nothing listens on the computer is gone, because the assistant bridge exists (off by default).
- **README.** The same facts about Remove Music and video files.
- **PRIVACY.md.** Remove Music's built-in model, CLAP plug-ins, and a part about the microphone, for the setting that keeps the last seconds from before Record.
- **SECURITY.md.** Every kind of file the app opens, and all three helper programs.
- **ROADMAP.md.** The rule on AI as it was changed on 2026-12-04, what is built, and CLAP.
- **docs/design-principles.md.** Said there are no tools with a trained model. There are two.
- **docs/clean-room.md.** Names every kind of project file that is read.
- **docs/codecs.md**, **THANKS.md** (reports since 0.70, and the first ones, which were never listed).
- **In the app:** the Playback speed setting named a menu that does not exist, and the Music Remover page said a model is always needed.
- `docs/roadmap-1.0.md`: voice restoration's test results.

## Checked, no change needed

- Rust crate licences, read with `cargo metadata` for the app, the program without the web view, the separator and the plug-in host: MIT or Apache-2.0 families, BSD, ISC, Zlib, BSL-1.0, 0BSD, CC0, MPL-2.0, Unicode-3.0 and CDLA-Permissive-2.0. LGPL-3.0 only on the two LAME crates, which are credited. `self_cell` and `r-efi` offer a choice, and the permissive one is used. `demucs-core` has no licence line in its manifest; its repository's licence is Apache-2.0, as `ATTRIBUTION.md` says. Nothing GPL-2.0-only, AGPL or unknown.
- The keys the guide names are the keys in `src/keymap/default.json`.
- The notices behind Help > About are up to date (758 entries).
- `docs/schools.md`, `TRADEMARKS.md`, `CLA.md` and `CONTRIBUTORS.md`.

## Changes with the web view

The branch that removes it has its own changes to `ATTRIBUTION.md`, `PRIVACY.md`, `README.md` and the guide. On that branch too: two rows of Settings > Video (Video player, and Fetch pictures straight from the program) only ever changed the web view, so they go.

## Needs the project lead

1. **Another editor's name in old pages.** Still open from 0.50 and 0.70: old release notes, hand-test pages, `docs/audition-shortcuts.md` and the opening of `docs/clean-room.md`. They can be reworded, or left as history. The names in importers and file formats are fine.
2. **Pages outside this repository:** the editor's page on thegcrn.com, and the repository's description and topics.
3. **Every Help link** should be pressed once before 1.0.
