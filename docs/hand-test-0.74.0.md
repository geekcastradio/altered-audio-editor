# Hand test for 0.74.0

1. Open a long file (ten minutes or more) in the Waveform editor with the Spectrum shown. Play with Follow Smooth on, then scrub: the playhead and the timecode move smoothly, with no flicker or stop-and-go. Zoom in eight steps and repeat.
2. Open a clip with music under speech. Clip > Remove Music, pick MDX-Net: the dialog says the model is built in. Run it and listen to the vocals-only result: the music is gone and the voice is not thin or watery.
3. Run it again with Demucs and compare. Then run a 48 kHz clip: the result has the same length and pitch as the source.
4. Settings > Music Remover: the engine choice is kept after closing and reopening the app.
5. Effects > Amplitude > Normalize on a stereo clip: the table shows Peak, RMS and Loudness for left, right and both. Normalize to RMS, then to loudness; tick "Each side on its own" with a clip whose sides differ and check both sides land on the target. The clipping warning shows when the gain would clip.
6. View > Show Average Level (RMS): a level shows over the waveform, and it hides again when switched off.
7. In the Waveform editor, turn on a Voice Chain with a Noise Reducer or a Limiter and change a setting: the waveform changes to match, without a long wait, and the old picture does not blank in between.
8. Add a file with File > Import or by drag and drop: it is left where it is and no copy question appears. In Settings > Session Media pick "Ask me each time" and add another: the question appears. Pick "Copy them into the session folder" and add another: a copy lands in the session folder.
9. Batch Convert: Shift-click selects a range, Ctrl+A selects all, a newly saved Voice Chain preset appears in the list, and a loudness match across many clips settles in one run.
10. Select three files in the Files panel, right-click > Insert into Multitrack: the three choices give one after another, each on its own track from the playhead, and new tracks.
11. Record a take of a few minutes and press Stop: the window keeps responding while it is finished.
12. On the Release page, check there are files for Windows, Linux, macOS (Apple silicon) and macOS (Intel). On a Linux and a Mac build, open Clip > Remove Music: it finds the separator and the built-in model (otherwise note the system and package).
