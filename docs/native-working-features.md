# Native interface: what works, step by step

Written 2026-12-21 for the project lead. The native interface (`native-ui`, start option `--ui=native` and the Windows window build) is off by default and the web interface stays the default. This page counts what the native window does end to end, not what it draws. It is the method behind the "working features" estimate. Update it whenever something changes.

How the estimate is made: the podcast editing workflow in CLAUDE.md, step by step, plus the common editing tools. Each row is a task an editor does. A row counts as working when the native window does the whole task with real audio and real files (not a picture, not a stand-in). Half counts for a row where the task works with a stated limit.

| Task | Native window | Count |
| --- | --- | --- |
| Open an audio file (Open window, drop, start option) | Works, off the window's thread | 1 |
| Open a saved session | Works for reading and playing (tracks, clips, media) | 1 |
| Play, stop, jump, loop, playhead follows sound | Works, unheard here (no sound card in the build box) | 0.5 |
| Mute, solo, track volume heard while playing | Works | 1 |
| Select, zoom, scroll in the Waveform editor | Works | 1 |
| Delete, crop, silence, cut, copy, paste | Works with the app's `wave_edit` rules, undoable | 1 |
| Fade in and out, Amplify, Normalize (peak, RMS, loudness) | Works, undoable | 1 |
| Invert, Reverse, Stretch (pitch kept) | Works, undoable | 1 |
| Undo, redo, History panel | Works | 1 |
| Save the edited audio (WAV, FLAC, MP3, AIFF, CAF; M4A on Windows) | Works with the app's own writers, fixed settings (WAV 32-bit float, FLAC and AIFF 24-bit, MP3 192 kbps); no sample type or tag choices | 1 |
| Move, split, delete clips on tracks; drop a file on a track | Works | 1 |
| Save a session | Writes a copy beside the original with the app's own session types and saver, including dropped, recorded and processed clips and new tracks; read back and checked with the app's loader and validator in a test; not yet opened in the real app | 1 |
| Record from the microphone | Works for the default input, unheard here | 0.5 |
| Mixdown of the session (same formats) | Works, no master chain or sends | 0.5 |
| Check Loudness of the mix | Works for the US, podcast, platform and custom targets | 0.5 |
| Built-in effects from the Effects menu (noise reduction, leveler, EQ, limiter, gate, de-esser, reverb and the rest) | Run with default settings over the selection, one undo step each; no settings, no slots | 0.5 |
| Voice Chain panel (slots, settings, per-track chains) | Works for Track Effects in the Multitrack editor: add, settings, on and off, remove, undo, saved in the session; plays live through the chain with a change heard in half a second, settings heard while dragged, included in mixdown and loudness; the app's 45 presets, Input, Output and Mix, slot reordering; no Clip Effects tab and no presets of your own | 1 |
| QuickPass | Works: silences, short noises, mark audio; Mark, Split, Strip. Repair and Turn Down not yet | 0.5 |
| Batch Convert | Works: files or a folder, WAV, MP3, FLAC, M4A, AIFF, a built-in Voice Chain preset, peak normalize, loudness targets, silence trim and short fades, tags and markers. Saved presets and format settings not yet | 0.7 |
| Transcribe, text editing, filler words, chapters | Not started | 0 |
| Publish Package (MP3 plus chapters, transcripts, notes, clips) | Not started (MP3 itself works through Save Audio As) | 0 |
| Markers, ad slots, chapters | Not started | 0 |
| Libraries | Partly: new, open, add files, put on a track | 0.5 |
| Drive Manager, soundboard | Pictures only | 0 |
| Settings, keyboard shortcut editing, workspaces | Pictures only | 0 |
| Spectral display, spectrum tools | Not started | 0 |
| Video, MIDI, plug-ins (VST3) | Not started | 0 |
| Speaker Balance, Sync Tracks | Working | 1 |
| Auto Mic Mix, Reduce Bleed | Not started | 0 |

Counted: 12.5 of 29 rows, but the rows are not equal weight. The Voice Chain rows are most of a podcast editor's work, so a weighted guess is lower: about 30 of 100 for a podcast editor's whole job (about 5 at the start of playback work, 15 after the editing was wired, 30 once the app's effects were included). The rows that move the number most now: the Voice Chain panel with settings and per-track chains, sessions the app can reopen, MP3 export and Publish Package, markers and chapters, transcription.

Long files stream (a 25 minute file takes tens of MB, not about a gigabyte), so the earlier memory caveat is gone.

Known limits that apply everywhere: the sound and recording code was type checked for Windows but never run on a real sound device (check by ear before trusting it); the app's own audio engine (`src-tauri/src/engine`) is not used, only its decoder and its effects.


Update 2026-12-21: Clip Effects tab built (per-clip chain and levels, live, saved, undoable). Estimate now about 55%. Not yet listened to by a person.

Update 2026-12-21: typing level values built (Input and Output boxes). Estimate about 56%.

Update 2026-12-21: master chain built (pick in Mixer, live, saved, undo). Bus chains still open (no bus tracks in the native model). Estimate about 58%.

Update 2026-12-21: markers built (add, delete, ruler and lane drawing, Markers tab, saved and reopened). Chapter export dialog, Range, rename and type change still open. Estimate about 60%.

Update 2026-12-22: Publish Package built (dialog, loudness, chapters inside, checked, host files). Chapter export dialog, Scan loudness and the Preset, Sample rate and Channels lists still open. Estimate about 62%.

Update 2026-12-22: Markers and Chapters export dialog built (previews, warnings, save). Estimate about 63%.

Update 2026-12-22: the native interface is wired into the program for testing (experimental switch in Edit > Settings > General, test builds carry aae-native.exe). See docs/native-handoff.md.

Update 2026-12-22: Multitrack time selection and range markers built. Estimate about 64%.

Update 2026-12-22: clip gain and fades are heard, kept through a cut and saved. Estimate about 65%.

Update 2026-12-22: Publish Package gaps, marker rename/search/type/drag and own Voice Chain presets built. Plug-in slots and marker colour not built. Estimate about 68%.

Update 2026-12-22: video pictures in a Video tab (Windows decoder untried). Estimate about 70%.

Update 2026-12-23: Speaker Balance and Sync Tracks work, with the app's own arithmetic, as one undo step each. Sync Tracks moves the selected track to match the first other voice track. Files dropped into the native window have no sound type, so mute a music track first; a saved session's music, effects and ambience clips are left out on their own.
Libraries in the native window uses the app's library files. Bins, search, preview, pictures, remove, the remembered list and Network Libraries are not built.
The Levels panel shows the master peaks and a clip light while the Multitrack editor plays through the engine. Track meters and meters in the Waveform editor are not shown yet.
The clip right-click menu and the Clip menu now run Trim, Fade In and Out, fade shapes, Mute, Lock, Invert Polarity, Audio Type, Clip Gain, Nudge, Move to Track, Bring to Front, Send to Back and Ripple Delete on the selected clip. Duplicate, Rename and Delete Empty Tracks work too. Still greyed: merge, group, loop, takes, stretch, masks, channel split and working on several clips at once.
Multitrack > Host Profile works, with the web interface's three profiles and chains.
Effects > Mark Breaths (experimental) works on the selected clip, with the web interface's detector, as one undo step. The web interface can do several clips at once; this window does one.
Unsaved changes to a session opened from a file are copied to the app's autosave folder every two minutes and on closing, so the web interface offers to recover them at its next start. New unsaved sessions and Waveform edits are not covered yet. The track header's right-click commands now run.
Update 2026-12-23: the Multitrack zooms and scrolls (wheel as on the web, zoom keys, Zoom to Selection and Session, playback pages along), shows the session video as a bar under the ruler (click or drag to scrub, grip to move its start), trims clips by their edges, drags fade handles, splits all clips at the playhead, and exports the selected clip and track stems. The video can be attached, saved and mixed into a copy of its file. Ruler drag scrubs with sound. None of this has been heard or seen on real Windows hardware yet. Still missing there: a scroll bar, track heights, selecting several clips.
