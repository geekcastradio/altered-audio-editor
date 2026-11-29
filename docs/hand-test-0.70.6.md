# Hand test for 0.70.6

Things to try on Windows. Each line says what to do and what should happen.

## Stacked Spectrum
1. Open a stereo file in the Waveform editor and show the Spectrum view. View > Stack Left and Right Spectrum: two panes appear, tagged L and R.
2. Draw a box in the L pane. Press Space: only the left channel plays the selected area. Do the same in R.
3. With a box in the L pane, Remove it. Only the left channel changes. Undo puts it back.
4. Try Repair and Spot Repair in each pane the same way.
5. Switch Stack off. One Spectrum shows again, and the L and R switches work as before.
6. Open a mono file: Stack is unavailable or has no effect.
7. Close and reopen the app: the stack setting is as you left it.

## Older Cool Edit sessions
See `docs/hand-test-ses-old-layout.md`: open the `.ses` files from issue 311. Tracks keep their names, each clip sits on its own track at its own position, and the notice lists what did not come across.

## MIDI files
See `docs/hand-test-midi-file.md`: import a `.mid` file, check the tracks and notes, export it back and open the result in another program.
