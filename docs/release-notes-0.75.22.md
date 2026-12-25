# Altered Audio Editor 0.75.22

## About the download size

The app carries two interfaces for now: the normal one, and the new one written in Rust that we are testing. That makes the Windows installer about 7 MB larger than it was in 0.75.16, and it may grow a little more. Once the Rust interface does everything the normal one does and has been tested, the old one comes out and the size goes back down.

You do not need to do anything. The Rust interface is off unless you turn it on in Settings.

## New, experimental Rust interface

- The Voice Chain panel is rebuilt: a power button on every effect and one for the whole chain, sixteen numbered slots you can drag between, presets by group with favorites, and preset files in and out. An effect dragged onto a track's header goes to that track as a copy.
- QuickPass in full: clicks, clipping, silence, short noises and sound; Repair, Strip, Turn Down, Split and Mark; your saved presets; and the open file in the Waveform editor.
- Batch Convert in full: saved chains, editable steps, zips and dropped files, naming patterns, tags and Output Settings.
- The Markers, History and Time Info panels and the status bar do what the normal ones do.
- Save writes over an open WAV, FLAC or MP3 in its own format, after asking.
- Cover art in the Metadata panel.
- The Drive Manager list shows dates and works from the keyboard. The Video tab fits its picture to the panel, with the start time as a number to type.
- Settings for copying audio into the session's folder.

## Fixed, experimental Rust interface

- Choosing a preset of one effect adds it to the Voice Chain. It replaced the whole chain.
- A Voice Chain that was switched off in a session stays off, and effects keep their numbered slots.
- Lists longer than the window scroll with the wheel. Their last rows could not be reached.
- A session can be saved on a computer with no sound output.

The Rust interface is off by default. Use a copy of your session.
