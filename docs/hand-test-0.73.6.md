# Hand test for 0.73.6

1. Open a long file in the Waveform editor. Turn Follow on, then Follow Smooth, and play. The waveform, ruler and level scale move without flicker. On Linux, try this first.
2. Scroll with the wheel and drag the scrollbar while stopped: the waveform moves smoothly with no blank flashes at the edges.
3. Zoom all the way in to single samples and play with Follow Smooth: the line does not switch to bars and back.
4. Zoom in and out with the wheel and with the zoom buttons: the picture catches up as quickly as in 0.73.5. Edit something (cut, fade, gain) and the waveform changes at once.
5. Turn on the Spectrum and scroll and zoom: no flicker, and the colors are the same as before.
6. Open a Multitrack session with several tracks and scroll sideways: the lanes do not flicker.
7. Play the playhead over a selection, markers and a recording take: they are drawn on top and stay crisp.
8. On Linux, start the editor with `ALTERED_SOFTWARE_DRAWING=1` and compare. Tell us which looks better.
9. Check that the Release page for this version has files for Windows, Linux, macOS (Apple silicon) and macOS (Intel).
