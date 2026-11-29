# Altered Audio Editor 0.70.6

A small release after 0.70.4. (0.70.5 was never published; everything in it is here.) It adds stacked left and right Spectrum views, opens older Cool Edit `.ses` sessions, imports and exports MIDI files and moves more of the channel rules into the Rust core. No new keyboard shortcuts.

## New

- **Stacked Spectrum.** For a stereo file, View > Stack Left and Right Spectrum (or the same item in the Spectrum right-click menu) shows the left and right channels one above the other. A selection belongs to the pane you draw it in: Remove, Repair, Spot Repair and Play Selected Area then touch only that channel. With the L and R switches in their usual state, the selection follows them as before. The setting is remembered.

- **Older Cool Edit `.ses` sessions open.** Sessions from Cool Edit Pro 1.2 to 2.1 now open with their tracks and clips in place. Each clip lands on the right track at the right position. Not read yet, and listed in the import notice: where a clip starts inside its file (clips start at the beginning of the file), and track volume, pan, effects, EQ and envelopes. Missing audio files are listed as usual, and files next to the session are found.

- **MIDI files.** File > Import > MIDI File reads a Standard MIDI File (format 0, 1 or 2) into MIDI tracks, one track per channel, with notes placed by the session tempo. File > Export > MIDI File writes the session's MIDI tracks and tempo as a format 1 file. Not read yet: pitch bend, controllers, program changes, and SMPTE time files (refused with a message). Tempo is stored in whole microseconds, so 90 BPM can read back as 89.99995.

## Under the hood


- **Rust channel rules.** The rules for which channels a Spectrum selection reaches, and which pane shows it, now live in the Rust core and are checked against the interface by one shared test file, so the two cannot drift apart. This is part of the move toward a native interface.
- **Rust undo history.** The bookkeeping behind the History panel (save points, merging quick edits, the history limit) now has a Rust copy, checked against the interface by a shared test file. Nothing calls it yet.
- **Favorites rules in Rust.** The pin, unpin and clean-up rules for Favorites have a Rust copy, checked against the interface by a shared test file.
- **HE-AAC high band decoder (not in this release's builds).** The code to rebuild the high band of HE-AAC files is in the source behind the `pure-he-aac` build option, tested and checked against FFmpeg, but it is switched off in release builds until the AAC patent opinion is in.

## Decisions

- No player controls for video. The video shows what the multitrack audio is playing, so it has no controls of its own.
- No maximize button on panels. "Maximize Panel Group" stays in the tab right-click menu.
- A real pop-out window for a second monitor is on the backlog.

## Known limitations

- **HE-AAC files** still lose their high band in this release. Convert to plain AAC for full quality.
- **Video:** no player controls (by decision), no rotation, 8-bit 4:2:0 only, no Matroska. The built-in decoder handles H.264 in MP4 and MOV only.
- **Cool Edit Pro 2 sessions with the `bk20` layout** are still refused with a message. The layouts checked so far open.
- **Not yet reproduced:** a blank Video panel with some files, and blue boxes when selecting several tracks.
