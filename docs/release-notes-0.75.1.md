# Altered Audio Editor 0.75.1

## New

- Edit > Settings has a Video page. The video settings moved there from Playback and Recording.
- Search boxes match every word you type, in any order: "depeche silence" finds "Depeche Mode - Enjoy The Silence". This covers Open Recent, Drive Manager, Libraries, Markers, Plugin Manager, Keyboard Shortcuts and the Voice Chain effect search.
- The Video details line shows how far the picture is behind the playhead while the frame decoder plays, once it is more than a quarter of a second off.

## Fixed

- Close (Ctrl+W) with the Files panel in front and files selected there removes those files.
- Audio devices that report 24-bit output, such as some ASIO drivers, can play and record. Not tried on ASIO hardware yet.
- With the system video player, jumping the playhead during playback pauses, seeks and resumes the picture. This should keep an MKV in step with the sound. Not tried on a real MKV yet.

## Known

- With the frame decoder, the picture can fall 4 to 5 seconds behind after a jump during playback. Stop and play fixes it. The new readout is there to find the cause. The system player is the default and is not affected.
- The native waveform (Settings > General, off by default, Windows only) is reported to lag and show blank areas on one PC. Leave it off for now.
