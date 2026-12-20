# Native interface: how a panel is compared with today's

Written 2026-12-20. The rule for the native interface is strict 1:1 with today's look and
behaviour, everything behind a switch, off by default, nothing deleted until the project lead signs
off. This file says how a native panel is compared with the web one, what is built for that, and
what has to be decided before more panels are drawn.

## What exists

- **Web reference pictures.** The CI job "Web UI pictures" builds the web interface, serves it, and
  takes pictures with the browser the runner already has (`default-1600x900.png`,
  `default-1366x768.png`, `default-1280x720.png`). The core is not behind it, so the session is empty
  and the bottom line says "Core not connected". Download `web-ui-pictures` from the run's
  Artifacts. A laptop-sized picture is in the set on purpose.
- **Native preview pictures.** The Linux job's `native-wave-preview` artifact draws what the native
  Waveform surface draws, on the processor, from the same uniforms as the shader
  (`src-tauri/src/native_wave_preview.rs`).
- **Logic in Rust.** The rules behind the panels (menus, keymap, actions, edit stack, automation
  recording, controller, markers, Normalize and the rest) are in Rust with shared fixtures. See
  `docs/swap-removal.md`.

## What compares a native panel with the web one

1. Open the two pictures side by side, same size.
2. Same layout, same colours, same text, same spacing. Anything that differs is a bug in the native
   panel, never a change to the web one.
3. Behaviour is compared on the project lead's PC, because it needs a window and a graphics card.

## Decided 2026-12-20: hybrid

The project lead chose **hybrid**: menus, dialogs and forms keep a web view for now, and the native
work comes first on the drawing surfaces. That matches the window spike (a native wgpu surface in
the window with the web interface around it) and the native Waveform surface that already exists
(`src-tauri/os-surface`, hidden since 0.75.3 until it is reworked), and not a full egui interface.
The earlier suggestion of egui with egui_dock was made for a full native interface; under hybrid it
is not needed yet and is **not started**. Source Sans 3 is only needed if the native surfaces draw
their own text (the time and level labels are drawn by the page today). Both stay provisional until
the project lead says otherwise. See `docs/decisions.md`, 2026-12-20.

## What must be decided before more panels are drawn

These are the project lead's to decide. Each is also a "not decided" item in `docs/decisions.md`.

| Decision | Why it blocks | Options on file |
| --- | --- | --- |
| The toolkit | Every panel is written against it, and a 1:1 match of text, docking and menus depends on it | the egui spike, the toolkit spike (egui and egui_dock), the window spike (a wgpu surface with a web view strip) |
| Text drawing | The panels are mostly text. 1:1 means the same font (Source Sans 3, already bundled) at the same sizes, with the same shaping | a text crate (needs its licence checked and credited in `ATTRIBUTION.md` first), or the toolkit's own |
| Hybrid or full | The window spike keeps menus and forms in a web view over a native drawing surface. Full means no web view | roadmap, "Full Rust interface" |

## Order, once those are decided (from the roadmap)

1. Waveform editor drawing on the native surface.
2. Spectrum and pitch views.
3. Meters, Levels, time display.
4. Video picture, after a decoder decision.
5. Multitrack lanes, last.

Each step gets a native preview picture next to its web reference picture in CI, so it can be
compared on a laptop before the project lead's PC is needed.
