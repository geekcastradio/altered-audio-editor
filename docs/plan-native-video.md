# Plan: draw the video picture natively (issue 493)

Date: 2026-12-22. Ask from the project lead: native drawing is the way to remove the back and forth between the decoder and the picture on screen, so move video up in the Rust order. Follows `docs/native-rendering-plan.md` and the airspace result of 2026-12-08.

## Why

Dean's 0.75.16 logs (both fetch routes) show a fast decoder (about 14 ms a picture), a fast paint (0.2 ms) and a fast fetch, yet gaps of 45 to 100 ms in most seconds and 300 to 700 ms after each backward seek. Every picture still goes decoder, then the page asks for it, then the web view carries it to a canvas. Each hop has its own timing. 0.75.17 removes one cause of stalls (backward seeks from a small step back of the panel's clock). The hops stay, and only drawing in the program removes them.

## What exists

- A native child surface under the main window, in the real Tauri window (`src-tauri/os-surface`, `src/commands/native_wave.rs`): rect tracking, hide and show under overlays, input handed back to the page. It draws the Waveform editor only, and it is hidden since 0.75.1 after Dean reported junk in the lanes. The cause is not found. Video depends on the same layer, so that cause comes first.
- The frame decoder (`src-tauri/os-video`): Media Foundation on Windows, a line of decoded and scaled pictures kept ahead of the playhead, hardware decoding as a setting.
- Pure drawing helpers in `src-tauri/os-draw` (added 2026-12-22): `video_fit` (letterbox rectangle) and `pick_picture` (which picture of a line to show at a playhead time; a late presenter skips ahead, a small step back keeps the picture on screen). Tested on Linux.

## Decoder decision

Keep the current decoder for the first native step. It already gives RGBA pictures scaled to the panel's width, 1280 at most (3.5 MB a picture). The surface copies each into a GPU texture (`queue.write_texture`). That copy is the same size the web view takes today, so it cannot be worse, and it keeps one decoder for both paths. Zero-copy (a shared Direct3D texture from the hardware decoder) is later and needs its own measurement. Alternative considered: a new decoder crate. Rejected for now because it adds a dependency and licence review for no gain at this step.

## Shape

1. The decoder thread pushes each decoded picture, with its time, to the surface thread through a bounded queue (about one second of pictures). No page request.
2. The transport publishes its position to the surface thread as a number and a time stamp (two atomics). The surface extrapolates the playhead from them on each screen refresh, so the picture follows the sound with no page in between.
3. Each refresh the surface runs `pick_picture` on the queue's times, uploads the chosen picture if it is new, and draws it fitted in the panel's box (`video_fit`).
4. The page keeps the controls and tells the surface the box, as it does for the Waveform surface, and hides the surface under every menu, dialog and floating panel.
5. Seek and pause stay requests: the page asks for a picture at a time, the decoder answers, the surface shows it.
6. The web path stays as the fallback and the default until the native path has been tried on the project lead's PC and on Dean's.

## Steps and gates

- V0 (built 2026-12-22): the SEEK log line shows what the line and the shown picture held when a request missed; the pure helpers above.
- V1: find and fix the junk Dean saw on the native Waveform lanes. Gate: Dean and the project lead run it without junk. Needs both PCs.
- V2: a still picture on the surface in the Video panel (no playback), under overlays, at the right place and size. Gate: the project lead looks at it.
- V3: playback on the surface clock. Gate: the playback log's gap counts (45 to 100 ms and over 100 ms) are better than the web path's on the same video, on the project lead's PC and Dean's.
- V4: default for one release, then Linux and macOS (the child surface is Windows only today).

## Risks

- Junk, flicker or blank areas from the surface (the Waveform history).
- The surface hiding under every overlay, so each popup has to report itself.
- Driver differences: Dean's machine behaved differently from the project lead's before.
- Nothing here can be seen in the build workspace. Every step from V1 needs a PC.

## Rules

Same as the rendering plan: no network, no new shortcut, no new dependency without a licence check (wgpu and winit are already in `os-surface`). Menus, shortcuts and undo steps stay as they are.
