# What is different here

This is `tauri-plugin-single-instance` 2.5.5 (Tauri Programme within The Commons Conservancy, MIT or Apache-2.0) with one part changed: on
Linux it uses `zbus` 6.9 instead of 5, in `src/platform_impl/linux.rs`. The change is marked `ALTERED AUDIO`.

`zbus` before 6.9 can be cut off from D-Bus by a message with an unknown header field (RUSTSEC-2026-0724, 2026-12-26).
No release of this plug-in uses the fixed one yet. `zbus` 6 has no blocking API, so each call is waited for with
`zbus::block_on`. Windows and macOS do not use `zbus`, and nothing changed for them.

When a later release uses `zbus` 6.9 or newer, drop this copy and its line under `[patch.crates-io]` in
`src-tauri/Cargo.toml`.
