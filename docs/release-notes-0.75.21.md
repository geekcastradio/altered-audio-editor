# Altered Audio Editor 0.75.21

## Fixed, normal view

- Exporting at another sample rate than the session's no longer says the check found a problem. The files were fine; the check compared them with the wrong rate.
- FLAC's compression level can be set in the export dialog.
- The Dynamics window is wide enough for its numbers, and the levers on the Opto Leveler and Tube Preamp point at the side that is on.
- A connected assistant that sets a track's pan sets the whole amount. It set a hundredth of it.

## Fixed, experimental Rust interface

- Ctrl+C, Ctrl+X and Ctrl+V work.
- Typing in a search box or a number is only typing. In 0.75.20 letters were also shortcuts.
- Every text field has a caret that goes where you press, a selection, copy and paste, undo, and Tab to the next field.
- Buses are heard and saved with their faders, pans and Voice Chains.
- Long files edit without a freeze.
- Import lists files in the Files panel and saves them with the session.
- The Editor and Mixer tabs come to the front of a panel docked beside them, such as 3D Space. The tab lit up and the other panel stayed.
- Files dropped from Explorer land where you let go.

## New, experimental Rust interface

- Export Mixdown, Save Audio As, Publish Package, Check Loudness and Edit Lists work in full. Track Stems and the Playlist's Export Each run while you go on.
- Several sessions open at once, each with its own undo and its own recovery copy. Their rows in the Files panel switch between them.
- Effect windows that float, with their graphs and meters, heard as you set them.
- Automation lanes and recording, header sends, effect setting lines on clips.
- MIDI tracks, the piano roll, the metronome and the Tempo strip (with Music Mode on), and the 3D Space panel.
- Session files from other programs open: .sesx, .ses, .rpp, .aup3, .aup4, .otio, .xml, .fcpxml, .dawproject.
- Pitch Tune and Pitch Curve, Remove Music, Mask to Frequency Range, Fit Music to Length, Run Process Chain, Edit Clip Part, Insert Session as Clip.
- The whole Libraries panel, the Files list with sorting and preview, the Phase Wheel, Favorites, Edit File Tags, Capture Noise Print.
- Controllers, the assistant bridge, the update check, themes, and the Settings pages for the Network Library, cache, backups and models.
- Track headers that size and move, tools over the lanes, right-click menus and wheel zoom as in the normal view.

The Rust interface is off by default. Use a copy of your session.
