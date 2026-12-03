# Hand test for 0.73.0

1. Put two overlapping clips on one track. An LY key appears in that track's header. Click it: each clip gets its own band with a line between. Click it again: they fold back.
2. Unfolded, trim, fade and drag a clip's level handle. They work as in a normal lane. Click each band's clip and it is the one that is selected.
3. Unfolded, drag the lower clip up a band, then drop. It goes to the back of the stack. Drag it down again: it comes to the front. Undo each.
4. Select one clip with a Parametric EQ in its Voice Chain. Clip > Mask to Frequency Range, a box from 0 to the clip's length and 0 to 180 Hz. After the wait, play: the cut acts on the low end only. Change the box: it waits again. Clip > Remove Mask: the cut acts on the whole clip. Undo and Redo both work.
5. Try the mask on a reversed clip. The menu item is disabled and says why.
6. Record a take on a track, then arm that track and punch in over the middle with Punch-in on and a time selection. Play from before the selection: the old audio plays, stops at the punch point while recording, and the new take replaces it. After stopping, the old audio is back outside the take.
7. View > Timecode Rate: pick 25, then 60. The display follows. Pick Timecode for the display and it keeps the chosen rate.
8. Open a Voice Chain slot menu and type "dynamics" in the search. Dynamics and Limiter are listed.
9. Spectrum view: select an area, Effects > Spectrum > Preview Voice Chain on Selected Area. Only the area changes, with a little untouched sound either side.
10. Play a heavy session and watch the status bar. Dropouts: N appears only when playback breaks up.
11. Remove Music on a long WAV: it finishes and the memory stays lower than in 0.72.
12. Add Echo, Chorus, Flanger, Phaser, Distortion and Multiband and open Presets on each. The new presets are listed and sound as named.
