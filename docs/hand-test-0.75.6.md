# Hand test: 0.75.6

Run the test files named here: `hand-test-premiere-xml.md`, `hand-test-final-cut-xml.md`.

Also check once:
1. Export a session with a faded clip as an Edit List for your video editor. The fade and the volume show in the program.
2. File > Import Session on a .fcpxml file from your video editor. Tracks, clip places and markers come in.
3. Open the Settings menu next to Help and pick a page. The dialog opens on it. Check Edit > Settings shows the same pages.
4. Play a video with the built-in decoder, then open the Video panel details line. Seeks should be few (a handful at most) during plain playback.
5. Open an .mkv file that starts late and jump to the start. No out-of-range error.
6. Start the app. A small loading window shows the logo until the main window appears. It should not flash on a fast start or stay after the main window shows.
