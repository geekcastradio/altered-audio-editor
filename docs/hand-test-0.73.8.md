# Hand test for 0.73.8

1. Open a file of about three minutes in the Waveform editor. Zoom in eight steps (so single samples are drawn). Play with Follow Smooth on: the waveform scrolls steadily with no flicker and no stop-and-go.
2. Do the same with the Spectrum shown as well. If it still stalls, hide the Spectrum and note whether the stall stops.
3. Zoom out a few steps and play: it stays smooth at every zoom.
4. Drag the scrollbar and use the wheel at the deep zoom: the waveform keeps up and never blanks.
5. Apply a gain change or a fade to a stretch and play over it at the deep zoom: the line matches the edit.
6. Record a short take with Follow on: the live take still draws and the view follows.
7. Check that the Release page for this version has files for Windows, Linux, macOS (Apple silicon) and macOS (Intel).
8. Record a take of a few minutes (more than one armed track if you can), then press Stop: the window keeps responding (menus open, the timeline scrolls) while the take is finished, and the take lands on its track as before.
9. Select three files in the Files panel, right-click > Insert into Multitrack > One After Another on the Selected Track: they sit one after another on one track from the playhead. Undo, then choose Each on Its Own Track, From the Playhead: they start together, the first on the selected track and the rest on empty tracks below, then new ones. Change Settings > General (several files dropped) and repeat: the menu choices give the same results.

