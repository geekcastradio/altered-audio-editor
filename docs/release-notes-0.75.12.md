# Altered Audio Editor 0.75.12

## Changed

- Video: pictures now reach the panel by a shorter route. Tester logs showed the decoder takes about 14 ms and painting about 0.1 ms, but each picture waited about 63 ms to cross from the program into the window, one at a time. The Frame Decoder now asks for up to three pictures at once, and fetches them through a direct route inside the program instead of the normal message channel. If the direct route ever fails, it falls back to the normal channel on its own.
- Settings > Video has a new box, "Fetch pictures straight from the program (Frame Decoder)". On by default. Untick it to go back to the normal channel if you see problems.
- The video playback log now shows which route each picture took (route=fast or route=standard) and, while the system player plays, a once-a-second line with how far the picture is from the sound.

## Under the hood

- Added two small open-source libraries from the SoundCraft project for later work: a SoundFont reader and a caption file reader and writer (SRT, WebVTT, TTML). Nothing in the app uses them yet.
- The privacy check now allows one narrow case: the video picture route, which stays inside the program and never leaves your computer. No other network code is allowed.

## Known

- The system player can still fall a little behind the sound on MKV files after a jump (issue 493). The new log line will show how far.
- Mac builds have not been tried by a person yet.
