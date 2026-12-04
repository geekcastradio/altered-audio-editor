# Altered Audio Editor 0.73.6

Drawing fixes for the flicker some people see while the view scrolls, mostly on Linux. No new keyboard shortcuts.

## Fixed

- **Flicker while scrolling (#426).** Every canvas that scrolls (the Waveform editor, the Spectrum, the Multitrack lanes) is now drawn off screen and shown in one step, and none of them is resized while you scroll. In 0.73.5 only the waveform, ruler and overview strip had the resize fix.
- **Samples at deep zoom no longer flash.** Zoomed in to single samples, the next stretch of samples is read ahead, so scrolling does not drop to the coarse bars and back while a read finishes.

## Changed

- **The waveform is pre-drawn.** The grid and waveform are drawn once for half a view more than you see on each side, so scrolling and Follow Smooth only move that picture. It is drawn again when you zoom, edit or run out of it. The playhead, selection, markers and recording take are drawn fresh on top every frame.
- **The Spectrum colors its picture once.** The colored picture of the Spectrum is kept while you scroll and zoom, instead of being rebuilt on every frame.
- **Linux uses the graphics card for the window.** The window is asked to draw on the graphics card from the start, not only when WebKitGTK decides it needs it. To go back to the system's choice, start the editor with `ALTERED_SOFTWARE_DRAWING=1`. WebKitGTK's own switches (`WEBKIT_DISABLE_DMABUF_RENDERER=1`, `WEBKIT_DISABLE_COMPOSITING_MODE=1`) still work and are listed in the guide. Windows and macOS already use the graphics card.

## Known limitations

- None of the drawing changes could be tried on a Linux screen where they were built. Please say whether the flicker is gone, with your distribution and version, X11 or Wayland, WebKitGTK version and graphics card.
- The Spectrum still computes its picture for the view only; drawing the whole file ahead of time is planned.
- Everything listed as a known limitation in 0.73.0 still holds.
