# Document review for 0.75.0 (light)

Started 2026-12-12 on 0.74.17. Covers what shipped since 0.70.0.

## Done
- User guide: added a video's audio tracks (Video section) and Clearing the cache with FLAC storage (Files, folders and settings). Guide tests pass.
- `PRIVACY.md`: still matches the app. No new network use since 0.70.0 (the Discord header button was removed, the Help menu link stays on the allow list).
- `docs/RELEASING.md`: matches the workflow. ASIO is now always built, so a failed ASIO build fails the release instead of shipping without it.
- README: ASIO line is right for release builds.

## Needs the project lead
- Done 2026-12-12: other products' names removed from the guide, Welcome dialog and comments (see decisions.md).
- `docs/guide-screenshots-wanted.md`: needs new pictures for Edit > Clear Cache, Settings > Cache and a video with two audio tracks in the Files panel.
- Pages outside the repo (thegcrn.com app pages, download page, repository description): check that they name ASIO and FLAC storage correctly.

## Checked at release (2026-12-12)
- `SECURITY.md`: reporting steps, supported versions and scope still true. The scope line already covers the system decoders, which now include the Media Foundation reader for AVI and WMV sound.
- Help menu links against the `links.rs` allow list: every link the menu opens is on the list, and the tests cover it.
- `docs/codecs.md`: last-checked line moved to 0.75.0. Added sound from video files, AVI, WMV and ASF through Media Foundation (Windows only), and the header check for files with a wrong extension.

## Left for the next release
- `ROADMAP.md` built items and the shortcut table against `src/keymap/default.json` were not compared line by line. No shortcut was added since 0.70.0.
