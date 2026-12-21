# Altered Audio Editor 0.75.14

## New

- File > Export > Edit Lists can now bake in Voice Chain effects. Each clip is rendered with its own and its track's effects, gain and fades to new audio files in a Media folder beside the edit list, and the edit list points at them, so another editor plays the processed sound at the same cuts. The box starts ticked when your session has effects. Track volume, pan and the Master level are not applied to those files, and a note says so.
- Libraries: right-click an item and pick Pull from Network Library to copy in the Network Library's bins. It only adds what your library does not have yet and never replaces anything.
- Settings > Cache and Files: Limit the cache to (No limit, 500 MB, 1, 2, 5, 10 or 20 GB). It is off by default. Over the limit, the program first clears files it can rebuild, and if that is not enough it tells you. It never deletes recordings or untitled files by itself.
- Settings > Video: Start a new log. The playback log starts fresh when it is turned on or the program starts, and loading another video does not clear it, so press this before each test.

## Known

- Video can still skip pictures on some machines (issue 493). Fetching a picture is now fast, and the logs show the skipping comes from how the window draws them. Drawing the video natively in the program is the planned fix.
- The system player can still fall a little behind the sound on MKV files after a jump.
- Mark Breaths is still experimental and its settings are still being tuned.
- Mac builds have not been tried by a person yet.
