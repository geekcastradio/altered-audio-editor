# Hand test for 0.74.9

1. Click a spot in the Waveform editor, then press Right Arrow. The playhead moves from the clicked spot, about 4 pixels. Hold it: the steps get bigger. Repeat with Spectrum on and in Multitrack.
2. Play a video that has far-apart key frames (a screen recording or a long-GOP download). Jump the playhead around while it plays. The Video panel details line shows no run of multi-second pictures, and the slowest figure is lower than in 0.74.8.
3. Turn on Settings > General > Experimental > Native waveform (Windows). Open a plain file, then turn on Spectrum and Pitch. The lane is never blank and the page draws it. Turn Spectrum off and the native lane returns.
4. Open Settings and type "wave" in the search box. The result rows (page name and match text) do not overlap. Open the update dialog (Help > Check for Updates when one is available): the change list rows do not overlap.
5. Open an mp4 with two audio streams. The Files panel lists each stream under the file. Select one and press Preview: that stream plays. Drag it to a track: the clip plays and draws that stream.
