# Altered Audio Editor 0.75.24

This version is about one thing: making the Rust interface look and work like the normal one.

## The Rust interface

- **Video settings are followed.** 0.75.23 ignored your picture sharpness, hardware decoding and built-in decoder choices there. They now work the same in both interfaces, and the playback log can be switched on without a restart.
- **Light theme.** Clips, waveforms, track colors and the spectrum have the same colors as in the normal view.
- **Icons are sharp** at every size.
- **Panels match.** Voice Chain, QuickPass, Batch Convert, Review, Spectrum Controls, the Metronome and MIDI track headers have the same layout. Spectrum Controls has its slider and typed frequencies.
- **Settings pages** match the normal view.
- A new track scrolls into view when it is below the others.
- The session keeps its file's name in the title after an edit.
- New fades follow the shape you picked, and end where you let go. Markers no longer jump when you start to drag them.
- In the Waveform editor, pasted audio stays selected, and a selection survives an edit.
- Clicking a MIDI track's lane no longer moves the playhead.

The Rust interface is off by default (Edit > Settings > General > Experimental). Use a copy of your session.
