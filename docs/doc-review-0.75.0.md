# Document review for 0.75.0 (light)

Started 2026-12-12 on 0.74.17. Covers what shipped since 0.70.0.

## Done
- User guide: added a video's audio tracks (Video section) and Clearing the cache with FLAC storage (Files, folders and settings). Guide tests pass.
- `PRIVACY.md`: still matches the app. No new network use since 0.70.0 (the Discord header button was removed, the Help menu link stays on the allow list).
- `docs/RELEASING.md`: matches the workflow. ASIO is now always built, so a failed ASIO build fails the release instead of shipping without it.
- README: ASIO line is right for release builds.

## Needs the project lead
- The guide names another product six times (shortcuts that follow its keys, its shortcut export, its panel keys). CLAUDE.md says other products' names never appear in docs or UI copy, with file-format interoperability as the only exception. Reword to "common editor shortcuts", or confirm these are allowed. Not changed here.
- `docs/guide-screenshots-wanted.md`: needs new pictures for Edit > Clear Cache, Settings > Cache and a video with two audio tracks in the Files panel.
- Pages outside the repo (thegcrn.com app pages, download page, repository description): check that they name ASIO and FLAC storage correctly.

## Not yet checked
- `SECURITY.md` supported versions line, `ROADMAP.md` built items, the Help menu links against `links.rs`, and the shortcut table against `src/keymap/default.json`. These are due at the start of 0.75.0 itself.
