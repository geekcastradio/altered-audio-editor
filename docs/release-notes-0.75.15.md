# Altered Audio Editor 0.75.15

## New

- Video: while a video plays, the picture now asks for its next frame on its own clock, a little ahead of the sound, instead of waiting for each playhead update. This should smooth the uneven gaps in issue 493. It is untested on real video, so please try it and send the playback log.
- Meters: the Voice Chain needle meter and strip meters now check less often once the reading has stopped moving, and return to full speed when it moves. This lowers the idle cost of an open session.

## Known

- Video can still skip pictures on some machines (issue 493). Drawing the video natively in the program is the planned fix.
- The system player can still fall a little behind the sound on MKV files after a jump.
- Mark Breaths is still experimental and its settings are still being tuned.
- Old Cool Edit session import reads track levels and volume lines. Pan lines are not checked yet.
- Mac builds have not been tried by a person yet.
