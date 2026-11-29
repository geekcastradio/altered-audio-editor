# Altered Audio Editor 0.70.7

A small release after 0.70.6. It fixes Open Recent for dropped files, reopens the window where you left it, adds a Save All choice when closing, and adds a Fine crackle setting and more built-in presets. No new keyboard shortcuts.

## New

- **The window reopens where you left it.** Size, position and maximized state are kept when you close the app. If the screen the window was on is gone (an unplugged monitor), it opens on a screen you still have, so it cannot end up out of reach.
- **Save All and Don't Save Any.** Closing the app with more than one unsaved item now adds these two choices to the question. Save All saves the other open sessions too (a session with no name asks where). Don't Save Any closes without more questions; recovery copies are kept either way. Audio files set aside in the Waveform editor can still only be saved from the Files panel, so those are still asked about.
- **Fine crackle in Click Repair.** A new setting (0 to 100%, off by default) catches the many small pops of a vinyl or tape transfer, not only the loud ones. Three Vinyl Crackle presets use it. Tested on the crackle sample from issue 149; by ear on real records is the real test.
- **More built-in presets.** De-Esser (male and female voice, light and firm), Hiss Reducer, Room Reducer, Sound Eraser (Gentle to Maximum), Gain and Pitch Shift now have presets in their Presets menu.

## Fixed

- **Open Recent forgot dropped files.** Only a single file opened with File > Open was remembered. Files dragged in or imported through the Files panel now go in too. Edit > Settings > Autosave has a new setting for how many Open Recent keeps (1 to 20, default 10).

## Known limitations

- The Fine crackle setting helps with dense small clicks but is not a full vinyl restoration tool. Sound Eraser is still a spectral subtraction; a very close match between the noise and the wanted sound will always leave some of it.
- Everything listed as a known limitation in 0.70.6 still holds, including HE-AAC files losing their high band in release builds.
