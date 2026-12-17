# Altered Audio Editor 0.75.11

## Changed

- Video: the picture sharpness while playing now starts at Automatic. Automatic keeps full size while your computer keeps up, shrinks the picture when it cannot, and returns to full size when you stop. A tester's playback log showed the picture was slow to reach the screen, not slow to decode, so a smaller picture is the quickest way to smooth it out. If you had Full size always (the old default), you are moved to Automatic once. Pick Full size always again in Settings > Video and it stays.

## New

- Settings > Editing has "Attach new markers to the clip under them". Off by default. When on, a marker you add over a clip moves with that clip. You can still attach or detach any marker from its right-click menu.
- The video playback log (Settings > Video) now also records how long each picture took to reach the panel and to paint. This helps find out where the time goes on slow computers. The log stays on your computer.

## Known

- The first pictures after a real jump on some MKV files are still slow with the frame decoder, and the system player can fall a little behind on MKV after a seek (issue 493). Playback logs from 0.75.11 will show where the time goes.
- Mac builds have not been tried by a person yet.
