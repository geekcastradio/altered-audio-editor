# Hand test for 0.75.3

See also `docs/hand-test-video-seek-end.md`, `docs/hand-test-filmcraft-loop.md`, `docs/hand-test-ad-read.md` and `docs/hand-test-native-hidden.md`.

1. Load a video, then put the playhead well past its end and play or click on the video lane. No "seek error" shows.
2. Settings > General has no Experimental native waveform box. The Waveform editor draws as usual.
3. Put an ad slot marker with a 30 s contract on a session with a 45 s read. Export a mix. The notice names the ad and both lengths.
4. Try the video editor loop in the guide: export a clip's audio, open it here, repair, Save, and the other editor picks up the change.
