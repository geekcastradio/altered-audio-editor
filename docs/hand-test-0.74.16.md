# Hand test 0.74.16

FLAC for recordings and untitled files (needs a real session on Windows).

1. Record a minute or two on a track. Save the session with Ctrl+S. A notice says the recording was saved as FLAC. In the cache folder (Settings > Cache shows where), the take has a .flac beside its .wav.
2. Close the session and open it again. The recording plays and looks the same.
3. Edit > Undo after the save: the recording still plays (the WAV is still there for a day).
4. Open an untitled file in the Waveform editor, leave it open, and save the session. That file is not compressed while it is open.
5. Settings > Cache: turn off "When saving, store recordings and untitled files as FLAC", record, save. The take stays WAV.
6. Settings > Cache > Clear Unused Edit Results: WAVs less than a day old stay. Keep the old WAV next to the FLAC until you have done steps 1 to 3.
7. Import a FLAC from Discord (or any FLAC): it opens, plays, and exports.
