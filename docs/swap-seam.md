# The swap seam (Rust next to TypeScript)

Added 2026-12-20. It lets the app run the Rust copy of an interface rule next to the TypeScript
one, so each rule can be checked in real use and swapped when it has earned it.

## Turning it on

It is off unless chosen. Edit > Settings > General > Experimental > Rust rule checks turns it on
from the next start (Compare is `shadow`, Use Rust is `swap`). The environment variable
`AAE_TWIN_CHECK` still works and wins over the saved choice. Off, nothing is sent to the core and
the app behaves as before.

| Value | Mode | What happens |
| --- | --- | --- |
| unset, or anything else | off | Nothing. |
| `1` or `shadow` | shadow | The TypeScript answer is always used. The Rust answer is worked out as well and any difference is logged. |
| `swap` | swap | As shadow for the rules that cannot wait. Code that calls `twinCall` uses the Rust answer and falls back to the TypeScript one if Rust cannot answer. |

On Windows, in PowerShell, from the folder with the program:

```powershell
$env:AAE_TWIN_CHECK = "1"
& ".\Altered Audio Editor.exe"
```

The variable only lives in that window, so the next normal start is off again.

## Where differences go

- `twin-parity.log` in the settings folder (`%APPDATA%\Altered Audio` on Windows, or `data\config`
  next to a portable program). One line per difference: time, rule, what differs, the input.
  The file stops growing at 1 MB.
- The developer console (a `[twin]` warning).

A line that says "Rust could not answer" means the rule is not one the core knows yet. It is not
a wrong answer.

## What is covered today

Rules in `src-tauri/src/twin_check.rs`, each hooked in the TypeScript where it is worked out:

| Rule | TypeScript | Used when |
| --- | --- | --- |
| `normalize.plan` | `planNormalize` | Effects > Normalize, as the target changes |
| `normalize.label` | `normalizeLabel` | The History label for Normalize |
| `settings.search` | `searchSettings` | Typing in the Settings search box |
| `network.notice` | `networkUpdateNotice` | The Network Library update notice |
| `stretch.settings` | `settingsOf` | Properties panel, stretch section |
| `marker.follow` | `followMarkers` | Any edit that moves a clip that has a marker attached |
| `marker.attach` | `clipForMarker` | Adding a marker, and the marker menu's Attach to Clip |
| `theme.effective` | `effectiveTheme` | Whenever the theme is applied |
| `assistant.read` | `answerRead` | An assistant reads the session through the MCP bridge (not `get_loudness`, which needs a measurement) |

## What can swap today

Only a call site that is already asynchronous can take the Rust answer without changing when the screen updates. Four are wired (`assistant.read`, `normalize.plan`, `normalize.label`, `network.notice`). The rest are shadow only. See `docs/swap-removal.md` for the list and what to delete after sign-off.

## Adding a rule

1. The Rust rule has a shared fixture test (see `docs/decisions.md`, port batches).
2. Add a case to `rust_output` in `src-tauri/src/twin_check.rs` that returns the same JSON the
   TypeScript returns, and a line in `tests/twin_check_fixture.rs` that runs the fixture through it.
   A rule whose input is big to build (a whole session) should build it only when `twinOn()` says
   the seam is on.
3. In the TypeScript, rename the rule to `...Ts` and make the old name call it, then
   `twinShadow("rule.name", input, out)` (see `normalize.ts`). Async callers use `twinCall`.

## Limits

- The first calls of a run, before the mode is known, are not compared.
- Shadow mode sends the rule's input to the core each time. Do not leave it on for long sessions
  on a slow machine; it is meant for a test run.
- Nothing leaves the computer. The log is a local file.
