# Hand test: 0.75.23

Do each in the normal view and in the Rust interface.

1. Put three heavy effects (or VST3 plug-ins) on a track. Press the lightning button under the Voice Chain. It turns amber, then blue when the file is made. Rest the pointer on it to read how it is going.
2. Play. It sounds the same as before. Move the fader and pan: they work as always.
3. Change one effect while it plays. You hear the change. Stop, wait a few seconds, and the button turns blue again.
4. Export the session with the switch on and off. The two files sound the same.
5. On a clip, open the small menu in the title bar, pick Chain Power, and add a point that switches it off. The effects stop there with no click.
6. On a track, open its automation lanes and pick Chain: Mix. Draw a line and play.
7. Put a Limiter on a track, press the button with the arrow and line, and push the fader up. The limiter holds the level. Press it again: the fader makes it louder.
8. Right-click an empty part of the timeline: Track Visibility has Load and Save Visibility Preset, and Clip Properties opens the panel.
9. Install a free CLAP plug-in. Effects > Plug-in Manager, Scan. Add it from Effects > VST3 and CLAP. Its window opens, moving a control in it is heard, and the session keeps its settings after a save and reopen.

## The Rust interface against the normal view

Do each in both and note anything that looks or works differently.

10. Open the program. Press Use an Empty Session. Arm a track, record a few seconds, press Space. The take lands on the track.
11. Press Space to play, Space again to pause, and Stop. Pause keeps your place, Stop goes back.
12. Double-click a track name and type a new one. Double-click a volume number and type 6 below zero.
13. Click a clip, move the playhead over other clips and press Ctrl+K. Undo it. Drag a clip to another track over a clip that is there.
14. Press Alt+T and type reverb, then Down and Enter. The effect lands on the clip you picked.
15. Open a file in the Waveform editor. Select a part, right-click it, delete it, undo it. Press = and - to zoom. Turn the spectrum on with Shift+D.
16. Open an MKV with several sound tracks and a video. Jump around. The sound is where the picture is, in both players.
