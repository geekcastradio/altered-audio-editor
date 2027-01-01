# Taking out the web view

**Done on the branch `hold/remove-web-view`, held until the project lead says go (2026-12-30).** What went and what stayed is in `docs/decisions.md` under that date. The rest of this page is the history: paths under `src/` are files that are gone.


## What the Rust interface still needs from the web shell (checked in the code, 2026-12-28)

The program without the web view exists: `app/`. It has its own window, menus, file dialogs, updater, icon and installers, and nothing of the web shell in its list of parts. Releases still ship the one with both interfaces.

| Part | How it is done | Checked by |
| --- | --- | --- |
| Updates | `src-tauri/updater`: our own reader of `latest.json`, with the same address, key, file names and signature check. The Rust interface uses it in today's releases already. The normal view keeps the web shell's updater until it goes. | Tests against a local server, with a changed file, a wrong key and an old file under a new number. It also downloads the real latest release and checks it. |
| Installers | The web shell's packager, used as a tool on the finished program (`scripts/app-conf.mjs`). It is not in the program. Same name, folder, uninstall entry and file types. | The workflow "Without the web view" puts it over 0.75.33 on Windows the way the old updater does. |
| Opening a file from Finder on a Mac | `src-tauri/os-open` hears the event a Mac sends. In today's Rust interface too. | The same workflow opens two files on a Mac: one that starts the program, one while it runs. |
| Icon, version details and file types in the Windows program | `app/build.rs` and `packaging/about.rs`. | The same workflow reads them back. |
| Old code | About 81,000 lines of web code, the command layer (`src-tauri/src/commands`) and the comparison hooks. | Deleted on the project lead's word, after he, the reporter of issue 493 and others have checked the Rust interface. |

On the day: point `release.yml` and `mac-build.yml` at `app/` (build there, then `node scripts/app-conf.mjs` and `tauri bundle` in that folder), and delete the web code.

Done 2026-12-28, found by comparing what each interface does at the start: settings are backed up at launch, half-written exports are cleared, settings of very old versions are moved, and reversed clips have the folder their copies go in.

The rest of this page is the history and the older plan.

Written 2026-12-20, for the sign-off after testing. Nothing here has been deleted. Turn the seam on
as described in `docs/swap-seam.md` (`AAE_TWIN_CHECK=1` for shadow, `swap` for swap).

Three states:

- **Swap wired.** The call site is asynchronous and one-shot, so with `AAE_TWIN_CHECK=swap` the Rust
  answer drives the app and the TypeScript is the fallback if the core cannot be asked.
- **Shadow only.** The TypeScript still answers; the Rust answer is compared and any difference goes
  to `twin-parity.log`. The call site is synchronous (a Svelte `$derived`, a store apply, a menu
  build), and a Rust call is asynchronous, so a swap there would change when the screen updates. It
  needs the call site rebuilt, which is the native interface's job.
- **Rust copy only.** The rule holds state in the web view, so it waits for the native interface.

## 1. Swap wired (test these first)

| Rule | Where it swaps | After sign-off, delete | Cannot be deleted yet because |
| --- | --- | --- | --- |
| `assistant.read` | `answerRead` in `src/app/assistant/read-tools.ts` (an assistant reading the session) | `answerReadTs` and its helpers (`pick`, `round`, `secondsOf`, `trackIds`, `sessionLength`) for every tool but `get_loudness` | `get_loudness` needs a measurement of the audio and stays in TypeScript |
| `normalize.plan` | `runNormalize` in `src/app/App.svelte` (pressing OK in Effects > Normalize) | the call in `runNormalize` | the dialog's live preview, `NormalizeDialog.svelte`, still calls `planNormalize` in a `$derived`, so `planNormalize` stays until that dialog is native |
| `normalize.label` | `runNormalize` (the History label) | `normalizeLabel` in `src/panels/editor/normalize.ts` | nothing else calls it, so it can go |
| `network.notice` | `maybeNetworkNotice` in `src/app/App.svelte` (start-up check) | `networkUpdateNotice` in `src/stores/network-library.ts` | `networkUpdates` and `networkUpdateCounts` stay until the Libraries panel is native |

## 2. Shadow only

| Rule | TypeScript | Sync call site that blocks a swap |
| --- | --- | --- |
| `settings.search` | `searchSettings` in `src/app/settings/search.ts` | `SettingsDialog.svelte` `$derived` (as you type) |
| `stretch.settings` | `settingsOf` in `src/panels/properties/clip-props.ts` | `PropertiesPanel.svelte` `$derived`, and the saved-settings check in `App.svelte` |
| `marker.follow` | `followMarkers` in `src/panels/markers/marker-follow.ts` | `SessionStore.apply` in `src/stores/session.ts`, in the edit path |
| `marker.attach` | `clipForMarker` in `src/panels/markers/marker-attach.ts` | the marker menus in `EditorPanel.svelte` and `MarkersPanel.svelte` |
| `theme.effective` | `effectiveTheme` in `src/app/theme.ts` | the theme effect in `App.svelte` |

## 3. Rust copy only (waits for the native interface)

| Rust | Replaces | Why it waits |
| --- | --- | --- |
| `spectrum_overview.rs` | `src/panels/editor/spectrum-overview.ts` | drawn by the Spectrum view |
| `rms_overview.rs` | `src/panels/editor/rms.ts` | called per pixel while drawing |
| `scrubber.rs` | `src/panels/editor/scrubber.ts` | drives the ruler drag |
| `keymap_state.rs` | `src/keymap/keymap.ts` | held by the key handler |
| `action_registry.rs` | `src/app/actions.ts` | menus and shortcuts all sit on it |
| `menu_model.rs` | the menu data in `src/app/menus/model.ts` | the web menu bar reads the TypeScript |
| `shell_rules.rs` | `src/app/theme.ts` (choices), `src/stores/mono-check.ts` (`soloSide` and the solo and mute logic), `src/app/asio-names.ts`, `src/panels/properties/focus.ts` (`isFresh`), `src/panels/voice-chain/effect-window.ts` (`clampBox`) | each is read by a store or panel |
| `preset_menu.rs` | `src/panels/voice-chain/preset-menu.ts` | the web context menu builds from it |
| `marker_menu.rs` | `src/panels/markers/marker-menu.ts` | the web context menu builds from it |
| `undo_stack.rs` | `src/commands/undo-stack.ts`, `src/commands/compound.ts` | every edit in the web interface goes through it |
| `auto_take.rs` | `src/app/auto-take.ts` | holds a take while playing |
| `controller_engine.rs` | `src/app/controller/controller.ts` | holds the surface's state |
| `native_wave_preview.rs` | (new) | pictures only |

Earlier port batches (before 2026-12-20) are listed in `docs/decisions.md` under "Rust port batch".

## What to do on sign-off

1. Run with `AAE_TWIN_CHECK=swap`, use each wired feature in section 1, and read `twin-parity.log`.
2. An empty log and the same behaviour means the Rust answer is right for that rule.
3. Then delete the TypeScript named in the third column, keep the call that asks the core, and
   remove the rule's `twinShadow` hook with it. Run `npm run check` and `npm test`.

## The changeover plan (2026-12-20, from the project lead)

The project lead's rule: when the switch to the native interface happens, the old web code stays
**embedded and selectable** until it is verified 1:1, and is removed permanently only on his word.
Nothing below is built yet except where marked; it is the design the work is shaped to.

### Three stages

| Stage | Which interface starts | The old one | What the project lead does |
| --- | --- | --- | --- |
| 1. Testing (now) | The web interface, as today. The native pictures and the swap seam are for checking only. | Is the app. | Compares pictures, runs with `AAE_TWIN_CHECK=1` or `swap`, reads `twin-parity.log`. |
| 2. Switched | The native interface. | Stays embedded in the program (its built files ship inside it) and can be chosen with a setting and a start-up switch, for example Help > Use the Previous Interface, and a command line flag. Choosing it restarts into the web interface with the same session. | Uses the native one for real work. Anything that is not 1:1 is reported, and he flips back while it is fixed. |
| 3. Removed | The native interface only. | Is deleted, in the list in this file, one feature at a time, on his word. | Signs off per feature. |

### How the pieces fit

- **Per feature, the Rust answer** is already selectable with `AAE_TWIN_CHECK=swap` for the four wired
  rules (section 1). Each stays selectable until its TypeScript is deleted in stage 3.
- **Per interface, native or web** is a start-up choice. The web interface's built files are part of
  the program today (Tauri embeds them), so keeping them embedded needs no extra work; what is not
  built is the native window that would start instead of them, and the setting and flag that pick
  between the two. The core (commands, session, audio) is shared by both, so a session opened in one
  opens in the other.
- **Hybrid** (decided 2026-12-20): the native drawing surfaces sit inside the same window as the web
  interface, panel by panel, each behind its own switch with the web version as the fallback, until
  the last panel moves and the web view is no longer needed.
- **Nothing is deleted** at stage 2. The deletion list above is only acted on at stage 3, and a
  feature leaves the list only when the project lead says it is 1:1.

### What is built and what is still needed before stage 2

Built (2026-12-21, off by default):

1. **A runnable native window.** `native-ui/` builds `aae-native` with `--features window` (egui on
   wgpu, the same drawing as the pictures, live). The CI workflow "Native interface window" builds
   `aae-native.exe` on Windows and keeps it as the artifact `aae-native-window-windows`. It shows
   the Waveform editor with a synthetic file (key `E` for the empty workspace, `Esc` to close). It
   opens no session and plays no sound.
2. **A start-up switch.** `src-tauri/src/ui_switch.rs`: with `--ui=native` on the command line or
   `AAE_UI=native` in the environment, the program starts `aae-native` from its own folder and ends
   its own start-up. If `aae-native` is not there or does not start, the web interface starts as
   usual. With neither set, nothing changes. `--ui=web` (or `AAE_UI=web`) asks for the web
   interface plainly and wins over the environment.

Still needed:

3. **A setting and a menu command** (Help > Use the Previous Interface) that remember the choice;
   today the choice is a start-up flag only. A saved setting touches the settings file format and
   its backup tests, so it waits for the project lead's go-ahead.
4. **Panels with data and interaction**, not only the drawing: selections, zoom and scroll, fades,
   envelopes and markers in the Waveform editor, then the other panels (`docs/native-interface-plan.md`).
5. **Opening the same session in both.** The native window opens no session yet.
6. **Shipping `aae-native` with the installer**, beside the main program, so the switch finds it.
7. The project lead's side-by-side checks per panel, on his computer.
