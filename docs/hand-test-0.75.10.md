# Hand test: 0.75.10

Check once, in this order:
1. Install over 0.75.9 on Windows. The editor starts and opens a saved session.
2. Multitrack: put a marker over a clip (Edit > Markers or right-click the ruler). Right-click the marker and pick Attach to Clip. The line turns solid and heavier. Open the Markers panel: the marker shows a small clip tag.
3. Drag the clip to a new place. The marker moves with it. Undo: both come back in one step. Nudge the clip and ripple delete the clip before it: the marker keeps its place on the clip each time.
4. Put the playhead on the clip after the marker and split the clip (Ctrl+K). A marker before the split stays with the left part. Add a second marker after the split point, attach it, split again after it, then drag the right piece: the marker goes with the right piece.
5. Right-click an attached marker and pick Detach from Clip. Drag the clip: the marker stays.
6. Help > About > Open source notices. A list opens with names, versions and licences. Type "mit" in the search box: the list narrows. Hide it with the same button.
7. Play a session with several tracks for a minute. No new crackle compared with 0.75.9.
8. Help > Check for Updates reports that 0.75.10 is current.
