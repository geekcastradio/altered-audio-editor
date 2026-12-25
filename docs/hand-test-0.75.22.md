# Hand test: 0.75.22

Use a copy of a session for everything in the Rust interface.

## Normal view

1. Open an MP3 that has a title, artist and cover in the Waveform editor. Cut a piece out and save. The title, artist and cover are still there in another program.
2. Do the same with a WAV from a recorder, with Save Audio As. Metadata still shows its broadcast information.

## Rust interface: starting and closing

1. Turn it on in Edit > Settings > General > Experimental and restart. The window is where you left it, and its title names the session.
2. Double-click a session in Explorer while it is open. It opens in the same window.
3. Edit a session, wait two minutes, then end the program in Task Manager. Start it again. It offers the session back.
4. Edit two audio files, then quit. The question has Save All and Don't Save Any.

## Rust interface: does it hold up in an edit

1. Open a real episode, a long one. Play it, zoom all the way out, scroll and zoom while it plays. Note anything that lags.
2. Drag three files from Explorer onto the tracks. They land together, and one Undo takes all three away.
3. Drag one from a library and one from the Drive Manager. A dashed box shows where it will land.
4. Rest the pointer on buttons. A tip says what each does. Rest it on a greyed menu command: it says why.
5. Effects > Amplitude > Normalize: the numbers change as you type.
6. In the Waveform editor, put an effect in the Voice Chain and play. The meters under the slots move.
7. Click another file once in the Files panel, then save. The file you are looking at is the one that is saved.
8. Record 30 seconds on two tracks. Record a fader move with the mouse wheel, with the track in Write.

## Rust interface: getting the episode out

1. File > Check Loudness, then the button that moves the Master.
2. File > Export > Session Mixdown as MP3 with chapters. Play the file in another program.
3. Save, close, open the same session in the normal view. It looks and sounds the same.

Write down what looks different from the normal view, what lags, and what does nothing.
