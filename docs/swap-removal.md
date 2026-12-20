# Swap status and removal list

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
