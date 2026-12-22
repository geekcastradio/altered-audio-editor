# Native interface: where the work stands (handoff, 2026-12-21)

For whoever (or whichever session) picks the native interface up next. The native interface is `native-ui/` (its own cargo workspace; `--features media` for the app's decoder, effects and writers, `--features window` for the window, `--features sound` on top of it for the sound device and the system Open window, which the Windows window workflow builds). It is off by default; the web interface stays the default; nothing old is removed.

## What it is built on
- **The app's own source, included with `#[path]`** in `native-ui/src/lib.rs` (never copied): the decoder, peak cache, undo history, `wave_edit`, `clip_edit`, `normalize`, `loudness_check`, the stretcher, the effects (`dsp/effects`), the session model, saver and validator, and the export writers. A fix in the app reaches the native window.
- **Pictures first, behaviour second.** Menus, dialogs and the Batch Convert and QuickPass bodies are replayed from dumps of the web page (`native-ui/data/*.json`, made by `native-ui/reference/*.cjs`); the Voice Chain panel and the effect settings dialogs are drawn in code. `docs/native-test-guide.md` says what to try; `docs/native-working-features.md` has the row-by-row table behind the working-features estimate (about 53 % at the last count); `docs/decisions.md` has one entry per step with what is not done.

## How things work (the parts that are not obvious)
- **`audio.rs`**: `Audio` is in memory (short), a temporary file read through a window a helper thread keeps filled (long), or `Live` (a track played through its Voice Chain). The sound thread only calls `read_rt`, which never waits and never reads the disk.
- **`waveedit.rs`**: the Waveform editor's open file is a one-track session of clips (the app's `wave_edit` builds the operations; a small applier here applies them). Edits never copy audio; effects, Invert, Reverse and Stretch (`bake`) write a new temporary file a piece at a time.
- **`shell.rs`**: `View` is all the state and every interaction (large). `edits.rs` holds the undo entries (the app's `undo_history` bookkeeping). `sources()` turns the view into what plays.
- **`live.rs`**: a Voice Chain on a track is run by a helper thread eight seconds ahead of the playhead; a change is heard in about half a second (the app's own engine does the same).
- **`session_save.rs`**: saves through the app's own loader, types and saver to "<name> (native edit).altaudio" beside the original, never over it; tracks and clips made in the window are carried (audio made in the window is written as WAV into "<name> (native edit) media"). `tests/session_roundtrip.rs` reads it back with the app's loader and validator.
- **`bin/window.rs`** is the window program: opening files on worker threads, the Open window, writing exports and sessions.

## Checks to run (all must stay clean)
`cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings` for no features, `--features media` and `--features window`, `cargo test --release` and `cargo test --release --features media`. CI uses a newer clippy than old toolchains do: keep the toolchain current (`rustup update stable`). The long-file memory test runs on request: `cargo test --release --features media --test long_file -- --ignored --nocapture`.

## What has never been checked
Nobody has listened to the sound, the live chains or the microphone. No session saved from the native window has been opened in the running app (only in the app's loader and validator). The memory and CPU comparison with the current build needs `native-ui/reference/measure.ps1` on a Windows PC.

## Next steps, in the order the project lead picked them
1. Clip Effects tab (a chain on a single clip, before the track's): per clip, the same live audio placed under the track's chain; the view's chain operations take a track today and need a target (track or clip).
2. Typing level values; saving presets of your own.
3. Master and bus chains; markers and chapters; Publish Package; transcription.


## Trying the native interface from a test build (2026-12-22)

1. Run the Test build workflow (Actions tab, or `gh workflow run test-build.yml --ref claude/epic-clarke-snnmhf`). The artifact folder holds `Altered Audio Editor.exe` and `aae-native.exe` side by side; BUILD.txt says whether the native one was built.
2. Start `Altered Audio Editor.exe`. Edit > Settings > General > Experimental: tick "Start the native interface instead of this one". It saves at once.
3. Close and start the program again: the native window opens. Untick the same box in the native window's Settings (Edit > Settings) to go back, or start with `--ui=web` (always wins).
4. For one run only: `--ui=native` (or `AAE_UI=native`) without touching the setting.
Nothing the native window writes goes over an existing file: sessions are saved as "<name> (native edit).altaudio" beside the original, packages refuse to replace one.
