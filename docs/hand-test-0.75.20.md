# Hand test: 0.75.20

Use a copy of a session for everything in the Rust interface.

## Normal view

1. Put a heavy VST3 plug-in in the Voice Chain of a file and apply an effect. Nothing waits for a picture.
2. View > Hide Voice Chain in Waveform hides the colored picture; the same row shows it again.

## Rust interface

1. Turn it on in Edit > Settings > General > Experimental and restart.
2. Open Settings. The page stays inside its box and scrolls to the Experimental switches. Try it with the window small and full screen.
3. Press Back to the Normal View. The normal view opens. Turn the Rust one on again.
4. Play in both editors. The sound comes from your chosen output and every meter moves.
5. Arm two tracks and record 30 seconds you do not need. Both takes land on their tracks.
6. Open a file, press the spectrum button, draw a box and try Play, -12 dB, Remove and Undo.
7. Effects > Plug-in Manager, Scan. Add a plug-in from Effects > VST3. Its window opens. Move a control, play, save, close and open the session: the setting is still there.
8. Note anything that lags, looks different or does nothing.
