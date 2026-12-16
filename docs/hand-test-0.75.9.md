# Hand test: 0.75.9

Check once, in this order:
1. Install over 0.75.8 on Windows. The editor starts and opens a saved session.
2. Open a video that stuttered with the frame decoder (Settings > Video). Play for a minute without seeking. It should run smoothly, with far fewer seeks in the playback log. Then jump around with the playhead a few times and play on.
3. Drag a CAF file and an MP2 file into the Files panel. Both show a duration and sample rate and play.
4. Multitrack: add a MIDI track and a clip, open Edit Notes, draw a few notes off the grid, turn Snap on, pick 1/8 and press Quantize. The notes move to the grid. Set Strength to 50% and draw again: they move halfway. Undo through Done and Undo puts the notes back as before. Tell us how the new controls look in the toolbar.
5. File > Import Session with a `.dawproject` file from a DAW if you have one. Tracks, clips and markers show up, with a notice listing what was left out. Send the file if it looks wrong.
6. Settings > MCP and Tools: turn on Let an assistant make changes. In Claude Code ask it to add a marker named Test at 10 seconds, then to rename it, then to remove it. History shows each as a step labelled Assistant, and Undo brings each back.
7. Help > Check for Updates reports that 0.75.9 is current.
8. On a Mac, if one is at hand: open the dmg, drag the app out, right click and Open, then open a WAV and play it. Note the Mac model and system version, and send what happened.

- MIDI clip stretch: in a session with a MIDI clip, hold Alt and drag its right edge. The clip and its notes should stretch smoothly with no snapping. A plain drag should still snap to a beat. Undo should bring it back in one step. Notes are not redrawn at the new scale while you drag, only after you let go, so say if that looks wrong.

- AIFF and CAF: Export a short session as AIFF, and again as CAF, at 16 and at 24 bit. Open the files in another player or editor. Try a file name ending in .aif too. They should play with no hiss or clicks.
- Start window: launch the app and read the logo. The title should be easy to read, with no box around the picture.
