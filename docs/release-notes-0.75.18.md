# Altered Audio Editor 0.75.18

## Fixed

- Video playback (issue 493): requests that arrived out of order made the decoder jump back to an earlier point about once a second, with gaps of up to 900 ms in the logs. The decoder now answers those from the pictures it just had. A real skip still works as before. This has been measured on our test machine and not yet on the reporter's file.
- Export now stops and names the clips whose files are missing, instead of writing silence.
- A cut or an undo no longer changes which of two overlapping clips is on top.
- Saving waits a moment when another program (antivirus, cloud sync) is holding the file, instead of failing.
- The editor asks before closing while a recording is running.
- Old Cool Edit session import: track pan and clip pan lines were 100 times too small.
- Experimental Rust interface: opening a file in the Waveform editor no longer loses the session's undo history or its unsaved flag.
- Experimental Rust interface: opening another session now asks to save the changed one first.
- Experimental Rust interface: sound plays to the output picked in the settings.

## New, experimental

- More menu rows work there, including Mix Paste, Paste with Crossfade, Paste to New File, both Fill commands and the stereo track rows.
- The interface written fully in Rust is inside the program for testing. It is off by default. Turn it on in Edit > Settings > General > Experimental, then restart. Untick the same box to go back. It is not finished: some menu rows are still greyed, and Save writes a separate "(native edit)" copy of the session. Use a copy of your session while testing.

## Known

- Video can still skip pictures on some machines (issue 493).
- The system player can still fall a little behind the sound on MKV files after a jump.
- Mark Breaths is still experimental and its settings are still being tuned.
- Mac builds have not been tried by a person yet.
