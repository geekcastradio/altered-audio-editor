# Releasing

Every update that goes out gets its own version, so a bug report can name the build. Releases are normal releases, not pre-releases, so GitHub's "latest" points at them and the in-app update check finds them.

1. Bump the version. One command changes all seven files that carry it (`package.json`, `package-lock.json`, `src-tauri/tauri.conf.json`, and `Cargo.toml` and `Cargo.lock` in `src-tauri` and `app`):

   ```
   npm run bump              # 0.49.0 -> 0.49.1
   npm run bump -- minor     # 0.49.1 -> 0.50.0
   ```

   Stay on 0.x until the editor is stable for daily podcast work; 1.0.0 marks that.
2. Open a pull request with the version bump (and the release notes and hand-test page), make sure CI is green, and merge it into `main`.
3. Start the build without making a tag: Actions, Release, Run workflow, branch `main`, and type the version (for example `0.50.0`). A version tag pushed by hand also works.
4. The Release workflow checks that the version matches the files, then builds the Windows installer, portable zip and MSI, the Linux AppImage and `.deb`, and the macOS builds for Apple silicon and Intel. Only when every one of them built does it make a **draft** release with `latest.json` and `SHA256SUMS.txt`. If there is no draft, a build is missing: open the run and use Re-run failed jobs, which keeps what did build.
5. Install the installer on a clean Windows machine and work through the hand-test page (`docs/hand-test-<version>.md`). A published release can't be changed, so test first.
6. Edit the notes, then publish the draft. GitHub creates the tag on `main` when you publish. That tag push does not build again: the workflow sees a published release already exists and stops.

Local build, from `app/`: `cargo build --release --features pure-he-aac`, then `node ../scripts/app-conf.mjs`, then `npx tauri bundle --bundles nsis`. The installer lands in `app/target/release/bundle/nsis/`. The packager is a tool that runs on the finished program; nothing of it is inside.

Signing on Windows is ready and waits for its account: `docs/signing-windows.md`. The Microsoft Store package: `docs/windows-store.md`.

Files are unsigned for now, so Windows SmartScreen shows a warning and the macOS app needs a right-click, Open the first time. `SHA256SUMS.txt` is attached to each release so people can check their download. Updates are signed with the project's update key, and the app checks that signature before it installs.
