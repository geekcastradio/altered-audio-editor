# Altered Audio Editor 0.75.17

## Fixed

- Video playback (issue 493): the logs showed the decoder going back to an earlier point about once a second, which emptied its read-ahead and caused gaps of 300 to 700 ms. The panel now keeps the picture it has when its own clock steps back a little, instead of asking for an earlier picture. A real jump back (a loop or a skip) still works as before. This may not fix everything, and it needs your logs to tell.

## New

- The playback log's picture line now ends its count with held-back, the number of times the panel kept a picture instead of stepping back. It helps show whether this fix was the cause.

## Known

- Video can still skip pictures on some machines (issue 493). Drawing the video natively in the program is still the planned larger fix, and it is not built yet.
- The system player can still fall a little behind the sound on MKV files after a jump.
- Mark Breaths is still experimental and its settings are still being tuned.
- Old Cool Edit session import reads track levels and volume lines. Pan lines are not checked yet.
- Mac builds have not been tried by a person yet. The Intel Mac files were missing from 0.75.16 and may be again.
