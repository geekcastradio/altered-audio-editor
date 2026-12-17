# Hand test: 0.75.12

Check once, in this order:
1. Install over 0.75.11 on Windows. The editor starts and opens a saved session.
2. Settings > Video: "Fetch pictures straight from the program (Frame Decoder)" is ticked.
3. Load a video. With the Frame Decoder (Settings > Video > Video player), play for a minute. Compare with 0.75.11: smoother? Scrub back and forth and note if the picture keeps up.
4. Untick the new box, close Settings, play again. It still works (this is the old route). Tick it again.
5. Turn on the playback log, play for 30 seconds, open the log. Lines starting with "page" end in route=fast when the box is ticked and route=standard when it is not. Send a few of these lines with your report.
6. Switch to the system player, play an MKV, jump ahead and play. Log lines starting with "player" show how far the picture is from the sound. Send a few.
7. Existing features still work: add a marker, drag a clip, save and reopen the session.
8. Help > Check for Updates reports that 0.75.12 is current.
