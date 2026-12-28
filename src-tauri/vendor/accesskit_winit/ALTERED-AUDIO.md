# Changed copy of accesskit_winit 0.34.3

Copyright the AccessKit Authors, Apache-2.0 (github.com/AccessKit/accesskit).

One change, in `Cargo.toml`: the Linux part (`accesskit_unix`) is left out. It brings in zbus 5, which has a security advisory (RUSTSEC-2026-0724) fixed only in 6.9. Windows and macOS are as released; on Linux a screen reader gets nothing, as before.

Use the released crate again once `accesskit_unix` builds on zbus 6.9 or later: delete this folder and the lines in `[patch.crates-io]` of `src-tauri/Cargo.toml` and `native-ui/Cargo.toml`.
