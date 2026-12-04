# Hand test for 0.73.7

1. Open a long file (an hour or more) in the Waveform editor and turn on the Spectrum. The part in view shows quickly. Wait a little: the rest of the file fills in behind it with no stalls while you scroll.
2. Zoom all the way out and scroll end to end: the picture is there at once, with no strips loading.
3. Zoom in close: the picture sharpens for the stretch in view, and until it does the built picture is under it with no blank flash.
4. Make an edit (cut a section, apply a fade) with the Spectrum showing: the part in view updates at once. Leave it alone for a couple of seconds, then scroll to a far part: it matches the edited audio.
5. Open a second long file, then go back to the first within a few minutes: its Spectrum is still there at once.
6. Open the Task Manager or System Monitor with a long file open and the Spectrum showing: memory use rises while the Spectrum builds and levels off. Open several long files in turn: it levels off and does not keep growing.
7. Leave the editor open without touching the first file for 10 minutes while using another: the first one's Spectrum is rebuilt the next time you open it (a short wait is fine).
8. Check that the Release page for this version has files for Windows, Linux, macOS (Apple silicon) and macOS (Intel).
9. On Linux (and Windows), play a long file in the Waveform editor with Follow Smooth on: the waveform scrolls steadily with no flicker, and the ruler, playhead, level scale and selection stay in place. Drag the scrollbar and use the wheel and zoom: nothing blinks or goes blank, including right after a zoom.
10. Record a take with Follow on: the live take still draws over the waveform and the view follows it.
