# Altered Audio Editor 0.75.2

## New

- Slide the view from the ruler. Drag the top few pixels of either ruler (the pointer turns into a hand), or drag with the middle mouse button on the ruler or the waveform, to scroll the timeline. Clicking lower on the ruler still moves the playhead.
- The Waveform editor's scroll bar is taller and easier to see, and a click beside its thumb jumps there.

## Fixed

- The Video Reference bar no longer moves the picture when you drag along it. A click or drag on the bar moves the playhead, like the ruler. Only the small grip at its left end moves the picture. This may explain some of the picture drifting out of step with the sound.
- Audio drivers that report a 0 Hz default rate, which stopped playback with "sample rate must be at least 1 Hz", now play at a rate from the driver's own list. Not tried on ASIO hardware yet.

## Known

- With the frame decoder, the picture can fall behind on video it cannot decode in real time. The system player is the default and is not affected by this.
- The system player can still drift on some MKV files. Not found yet.
- The native waveform (Settings > General, off by default, Windows only) is reported to lag and show blank areas on one PC. Leave it off for now.
