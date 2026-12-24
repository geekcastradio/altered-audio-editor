# Altered Audio Editor 0.75.19

## Fixed, experimental Rust interface

- Opening a file in the Waveform editor no longer loses the session's undo history or its unsaved flag.
- Opening another session now asks to save the changed one first.
- Sound plays to the output picked in the settings.

## New, experimental Rust interface

- More menu rows work, including Mix Paste, Paste with Crossfade, Paste to New File, both Fill commands and the stereo track rows.
- Open Recent lists the same entries as the normal view.

The Rust interface is off by default. Turn it on in Edit > Settings > General > Experimental, then restart. Untick the same box to go back. It is not finished: some menu rows are still greyed, and Save writes a separate "(native edit)" copy of the session. Use a copy of your session while testing.

The normal view has no changes in this release.
