# Hand test: 0.75.14

Check once, in this order:
1. Install over 0.75.13 on Windows. The editor starts and opens a saved session.
2. Open a session with a Voice Chain on a clip. File > Export > Edit Lists: the box Bake in Voice Chain effects is ticked. Export an OpenTimelineIO file to a folder. A "<session> Media" folder appears with one WAV per clip, and the clips sound processed when played.
3. Untick the box and export again. No new audio files are made.
4. Settings > Cache and Files: Limit the cache to 500 MB, then close Settings. Nothing breaks. Set it back to No limit.
5. Settings > Video: tick Write a playback log, play a video, then press Start a new log. Show the log file: it is short and starts after the press.
6. Libraries: with a Network Library folder set, right-click an item and pick Pull from Network Library. Bins you lack show how many items are new. Pull one. Pull it again: nothing is added twice.
7. Existing features still work: add a marker, drag a clip, Effects > Mark Breaths on a clip, save and reopen the session.
8. Help > Check for Updates reports that 0.75.14 is current.
