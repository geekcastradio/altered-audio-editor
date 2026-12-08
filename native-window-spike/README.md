# Window spike (step 2 of the native rendering plan)

A small program, not the app and not part of any release. It plays no sound and reads no files.

What it tests:

- A winit window with a wgpu surface draws a three-hour synthetic waveform on the GPU, one pixel column per instance.
- On Windows, a transparent child web view sits over the top strip of the window, like menus and panels would.
- The mouse and keyboard reach the right place: the web view strip, or the waveform behind it.

Controls: drag on the waveform to scroll, wheel to zoom at the pointer, click to move the playhead, Space to play or stop, 0 to zoom out fully, Home to go to the start. The strip has buttons and a text box to test the web view.

Run (Windows, from this folder): `cargo run --release`, or take the `.exe` from the "Window spike" workflow run (Actions, the run, Artifacts). It needs the WebView2 runtime, which Windows 10 and 11 already have.

What to send back:

1. `window-spike.log` (written in the folder you run it from).
2. The frame time in the strip while fully zoomed out, while zoomed in, and while dragging.
3. Whether scrolling and scrubbing feel instant.
4. Whether the strip is see-through over the waveform, whether it stays put when you resize or maximize the window, whether typing in its box works, and whether Space and the wheel still work over the waveform.
5. Your graphics card.

## Second build (2026-12-08)

First tests showed drawing stopping while the web view kept working, a waveform that shrank to the left
at full zoom out, and blocky steps when zoomed in. This build asks for a frame whenever the loop goes
idle, stops zooming out past the whole file, and blends between blocks when zoomed in. If drawing ever
stops, the log says `no frame for half a second` and then `frames running again` if it recovers.

## Third build (2026-12-08)

The second test ran clean: no stalls after start, steady 16.67 ms frames through a maximize and fast
zooms. The playhead ran about fifty times too slowly because its clock left out the wait for the
screen. That is fixed. A click without a drag moves the playhead; a drag scrolls and leaves it alone.
The first frame is no longer counted in the frame stats, since it waits for the graphics card and the
web view; that wait made the first seconds of the stats look slow when they were not.
