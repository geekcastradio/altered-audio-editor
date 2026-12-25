# Hand test: 0.75.21

Use a copy of a session for everything in the Rust interface.

## Normal view

1. Export a 48 kHz session at 44.1 kHz with "Check the file after saving" on. It says the file is checked and fine.
2. Pick FLAC in the export dialog. Format settings has a Change button with the compression level.

## Rust interface: does it hold up in an edit

1. Turn it on in Edit > Settings > General > Experimental and restart. Open a real episode.
2. Copy, cut and paste a clip with the keys. Undo each once.
3. Type in the Files search. Nothing else happens. Press Space with no field open: it plays.
4. Drop a file from Explorer on a track, between two clips. It lands there.
5. Open an effect's window, move a dial while it plays, and hear it.
6. Record 30 seconds on two tracks. Record a fader move with the track in Write.
7. Zoom with the wheel, scroll, trim, fade, split and ripple delete. Note anything that lags.
8. Open a second session. The first keeps a row in the Files panel. Double-click it, undo something, and switch back with Ctrl+Tab.

## Rust interface: getting the episode out

1. File > Check Loudness, then the button that moves the Master.
2. File > Export > Session Mixdown as MP3 with a loudness target, chapters and the check on. Play the file in another program.
3. File > Publish Package. Open the folder and look at the files.
4. File > Export > Track Stems.
5. Save, close, open the same session in the normal view. It looks and sounds the same.

Write down what looks different from the normal view, what lags, and what does nothing.
