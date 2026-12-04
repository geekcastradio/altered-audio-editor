# Altered Audio Editor 0.73.7

The Spectrum is worked out for the whole file in the background, so it is on screen the moment you open or scroll it. No new keyboard shortcuts.

## New

- **Whole-file Spectrum, ready ahead of time.** When a file is open, the editor builds the Spectrum for all of it in the background, the part you are looking at first. Opening the Spectrum, scrolling and zooming out then draw from what is already built, with no wait. Zoomed in close, the fine detail of the stretch you are looking at still comes in as before, with the built picture under it in the meantime. The background work stands aside while you scroll.
- **Memory is kept in check.** The built Spectrum is held in memory under a 320 MB budget, and a very long file gets coarser columns so it never takes more than 40% of that. A Spectrum nobody has looked at for 10 minutes is dropped, and when the budget is full the one looked at longest ago goes first. The one you are using is never dropped. Coming back to a file within 10 minutes finds it still there.
- **Waveform data is released too.** The waveform's peak data for files you have not drawn for 10 minutes is released (and under memory pressure the least recently drawn go first, but never one drawn in the last minute). It loads again from the disk cache the next time it is needed.

- **Follow Smooth no longer redraws the waveform (#426).** The waveform picture is now its own layer under a thin overlay. While the view scrolls, the layer is slid on the graphics card, and only the selection, playhead, markers and level scale are redrawn. This is the fix for the whole-waveform flicker seen on Linux (X11, WebKitGTK 2.52) with Follow Smooth. Manual scrolling and zooming use the same path.

- **Faster Spectrum coloring.** The picture for each loaded stretch of the Spectrum is colored with one write per pixel instead of four. This is a first step against the playhead stutter reported with the waveform and Spectrum playing together (#426); it may not be the whole cause.

## Known limitations

- After an edit, the Spectrum for the whole file is built again once things go quiet for a moment. Until then the picture outside the part you are looking at may show the audio from before the edit. The part you are looking at is always exact.
- The 320 MB and 10 minute limits are fixed in this version. They are not settings yet.
- Sample-level waveform detail at deep zoom is still read as you go; only the peaks are cached.
- The Follow Smooth change was built without a Linux screen to look at. Please say whether the flicker is gone. If it is not, say so and start from a terminal with `ALTERED_SOFTWARE_DRAWING=1` to compare.
- This was built without a way to time it on a real computer. Please say whether the Spectrum now feels instant, and how long your file is.
- Everything listed as a known limitation in 0.73.0 still holds.
