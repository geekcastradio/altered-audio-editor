# Altered Audio Editor 0.75.16

## New

- Settings > Video: the playback log is now short. It writes one summary line a second instead of a line for every picture. A test of about 30 seconds with a few skips fits in a GitHub comment. Each line gives the number of pictures, how long they took to get and paint, the gaps between pictures, and what the decoder did. Skips (seeks) still get their own line.

## Known

- Video can still skip pictures on some machines (issue 493). The logs show the gaps open up between the decoder and the web view that shows the picture. Drawing the video natively in the program is the planned fix, and it is not built yet.
- The system player can still fall a little behind the sound on MKV files after a jump.
- Mark Breaths is still experimental and its settings are still being tuned.
- Old Cool Edit session import reads track levels and volume lines. Pan lines are not checked yet.
- Mac builds have not been tried by a person yet.
