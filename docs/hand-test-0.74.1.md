# Hand test for 0.74.1

1. Open a session with a 25 fps video and play it in Multitrack for 30 seconds. The picture keeps up with the sound. Then open Help > Show Log: the video picture line shows its average time, and no repeated "canvas with a width or height of 0" error appears.
2. Play a long file in the Waveform editor with the Spectrum shown and Follow Smooth on. The playhead moves smoothly and the waveform does not flicker.
3. Switch the theme (light, dark, system) while the Waveform editor is open: the waveform and Spectrum change colors at once.
4. Help > Show Log: Refresh, Clear numbers, Copy and Close all work, and Close comes before Copy.
5. Scrub the video back and forth by dragging the playhead: pictures appear for every position, with no black frames.
6. Zoom the Spectrum in until single words fill the view, then play and drag the slider across the file: the Spectrum is drawn ahead of the view and never shows a blank or stretched picture for long.
7. On the Release page, check the files for Windows, Linux, macOS (Apple silicon) and macOS (Intel).
