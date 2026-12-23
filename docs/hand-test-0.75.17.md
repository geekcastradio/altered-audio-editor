# Hand test: 0.75.17

Check once, in this order:
1. Install over 0.75.16 on Windows. The editor starts and opens a saved session.
2. Play a video with the frame decoder for about 30 seconds. Compare the smoothness with 0.75.16: fewer stops and fewer long gaps.
3. Settings > Video: tick Write a playback log, press Start a new log, play about 30 seconds with a few skips, then show the log. Picture lines now include held-back=N. Request lines marked SEEK should be rare, only at your skips.
4. Skip back a short way while playing (a click on the ruler, about a quarter of a second or more). The picture follows. Stop, move the playhead back a little, press play: the picture is the right one at once.
5. Existing features still work: add a marker, drag a clip, save and reopen the session.
6. Help > Check for Updates reports that 0.75.17 is current.
