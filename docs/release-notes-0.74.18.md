# Altered Audio Editor 0.74.18

## New

- Native waveform (Edit > Settings > General, Windows) now draws the level lines and time lines, and draws clips that have gain. It still looks the same as the normal drawing.
- .mov and .m4v files now open in the Waveform editor and Multitrack like .mp4 and .mkv, and Edit File works on them.

## Fixed

- While recording, the lane keeps its background and grid.
- The search row in right-click menus works from any row, including the effect slot menu in Voice Chain.
- Close Audio File (Ctrl+F4 or Ctrl+W) also removes the file from the Files panel when nothing in the session uses it.
- Clearing the cache on close and Edit > Clear Cache work as described in 0.74.17.

## Other

- The user guide and welcome text no longer name other products. The guide gained sections on video audio tracks and clearing the cache.
- Not fixed yet: an MKV can drift out of sync with its picture just after a seek, and its picture can play in a stop and go way. AVI and WMV still cannot be opened for audio.
