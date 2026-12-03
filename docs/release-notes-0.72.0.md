# Altered Audio Editor 0.72.0

Fixes from testing and from your reports, plus a few small features. No new keyboard shortcuts.

## New

- **Edit just a clip's part.** Clip > Edit Clip Part in Waveform Editor opens only the part the clip plays, in a copy with a second either side, kept in a Clip Parts folder next to the session. The clip plays that copy from then on, so saving in the Waveform editor changes this clip and no other. One undo puts it back. Settings > Clips has a choice to make double-click do this (off by default, so double-click still opens the whole file).
- **Export selected clips.** File > Export > Selected Clips opens the export dialog on that choice.
- **Spectrum Controls panel.** The Spectrum settings have their own panel (Window menu, beside Levels) and a Fire colour choice.
- **File > Restore From Backup.** Pick one of the numbered backups of the open session. The file it replaces is kept as a "before restore" copy.
- **Apply Voice Chain to Selected Area.** In the Spectrum view, run the Voice Chain on only the selected sounds. Everything else stays as it was.
- **Snap strength.** Right-click the Snapping button to pick Light, Normal, Strong or Very Strong.
- **Overlap mark.** A short red line along the top of a clip where another clip lies on it. Crossfades are not marked.

## Fixed

- **Moving a clip while playing.** Moving, trimming, fading or muting a clip used to restart the audio, which you could hear as a gap. The change now slides into the running playback.
- **Double-click on a clip's level or fade handle** resets it. It used to open the clip's file.
- **Remove Music** no longer opens a black console window, and Remove Music from Files can save as WAV, FLAC, MP3 or M4A. The progress card names the Preparing step. Both are in the Clip menu now.
- **Waveform editor** outline no longer shows steps at medium zoom.
- **Open Session** takes `.ses` files as it does `.sesx`.
- **macOS:** audio files now appear under Open With in Finder, and a file opened that way opens in the app.
- **Dropping files on the empty start window** opens a New Session with them.
- **Dropping a clip** no longer flashes its old place first.

## Known limitations

- Windows is the tested system. The macOS Finder fix was built but has not been tried on a Mac.
- Not checked on a real PC yet: the playback fix (listen for a gap when you move a clip while playing), the Spectrum Controls panel, Restore From Backup, Apply Voice Chain to Selected Area and Edit Clip Part. Please report what you find.
- Everything listed as a known limitation in 0.71.0 still holds.
