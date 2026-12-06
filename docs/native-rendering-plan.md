# Plan: native rendering for the Waveform, Spectrum, Multitrack and video

Date: 2026-12-06. Ask from the project lead: move the drawing of the Waveform editor, Spectrum, Multitrack and video into Rust and onto the GPU, so scrolling, scrubbing and playback feel as fixed and instant as Audition's, and keep the web view for menus and panels for now. This narrows the longer plan in the project notes (phased move to a Rust interface, option A, the hybrid shell). It does not change the 1.0 goal of a full Rust interface.

## Why start here

The drawing is where the lag and flicker reports come from. The web view adds copies and timing we cannot control: pixels go from Rust through the web view to a canvas, and the browser composes the window. 0.74.0 to 0.74.2 removed the causes in our own code (redraw per tick, columns cut at changing places, decode on request). What is left is mostly the web view itself, which only a native surface removes.

## Shape

- A Rust crate for drawing, with no Tauri types: the same code draws on screen and in tests.
  - Waveform columns from the peak cache on a fixed absolute grid (the 0.74.2 rule), min and max per column, optional average level.
  - Spectrogram strips colored from the cached strips, drawn as a texture and slid, not redrawn.
  - Video frames uploaded as a texture from the frame line the decoder already keeps.
  - Playhead, selection and markers as a thin overlay on top.
- A native window: winit plus wgpu draws the surfaces. The web view for menus and panels is a child of that window, as in the official wry example that pairs a wgpu window with a child web view (checked 2026-12-06; wry lists child web views on Linux as X11 only).
- Interaction moves with the drawing. Click, drag, scrub, zoom, scroll, selection, brush and lasso in those views must be handled in Rust, because the web view no longer sees the mouse there. Today that logic is TypeScript (selection, zoom, follow, clip editing in `EditorPanel.svelte` and `WaveformView.svelte`). It is ported with shared fixtures, so both versions give the same answers while both exist.

## Steps

1. **Rust drawing crate, drawn on the CPU first.** Waveform columns and the spectrogram colorizer in Rust, tested in the workspace with pictures compared pixel for pixel. Shown in the current canvases as ready-made tiles, so the gain can be measured on Windows with Help > Show Log before any window work. Gate: it is no slower than today.
2. **Window shell spike.** winit window, wgpu surface, one child web view, one waveform drawn on the GPU from the peak cache. Windows first. Questions to answer: does the child web view sit and resize cleanly, does keyboard and mouse input route correctly, can a part of the web view be transparent over the surface. Gate: the project lead runs it on his PC and says whether scrolling and scrubbing are instant.
3. **Waveform editor, then Spectrum, then video, then Multitrack lanes** in that order, each with its interaction ported and its menu entries, shortcuts and undo steps unchanged.
4. **Linux and macOS.** Each system needs its own check of the child web view and the surface. Linux with Wayland is the likely hard case.

## Rules

- Same menus, shortcuts, names and undo steps as today. No new shortcuts.
- Any new dependency has its licence checked and credited in `ATTRIBUTION.md` first (wgpu and winit are MIT or Apache-2.0; to be confirmed when added).
- No network, no telemetry. Nothing about the GPU path is sent anywhere.
- Native work ships in separate versions, so a regression is easy to pin, and the web drawing stays as a fallback until the native path is the default.

## Risks

- Mouse and keyboard routing between the native surface and the web view, on every system.
- Text and IME stay in the web view for now, which is the reason for the hybrid.
- The interaction code is large (the Multitrack panel is about 4,000 lines), and it has to match today's behavior exactly.
- Anything that has to be seen on a real screen cannot be checked in the build workspace, so each step needs the project lead's PC.

## Not decided

- Whether the native window replaces the Tauri window or the app ships two builds side by side during the move. The spike in step 2 decides.
- GPU backend per system (DirectX 12 on Windows, Metal on macOS, Vulkan on Linux is the usual choice).

## Progress

- 2026-12-06, step 1 started: `src-tauri/os-draw` holds the peak-column math (pick level, peak range, smooth range) and a bar rasterizer that draws coverage with fractional pixels. `tests/fixtures/columns.json` is written by the interface's own code (`columns-fixture.test.ts`) and read by the Rust test, so both give the same columns. Not yet shown in the app; next is calling it from the Waveform editor's picture and timing it with Show Log.
