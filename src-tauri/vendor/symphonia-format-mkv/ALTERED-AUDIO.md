# What is different here

This is `symphonia-format-mkv` 0.6.1 (The Project Symphonia Developers, MPL-2.0) with one part changed: seeking,
in `src/demuxer.rs`. Each change is marked `ALTERED AUDIO`.

After a seek the original gave blocks the time of the cue instead of the cluster they are in, jumped past the
other tracks' blocks, and could answer with a frame it had read before the seek. The sound of a video in an MKV
then started up to 5 seconds away from its picture (issue 493, 2026-12-26).

When a later release seeks to the right place, drop this copy and the `[patch.crates-io]` lines in
`src-tauri/Cargo.toml` and `native-ui/Cargo.toml`. `src-tauri/tests/mkv_seek.rs` tells whether it does.
