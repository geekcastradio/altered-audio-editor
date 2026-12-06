# Altered Audio Editor 0.74.3

Smoother scrolling and playback, and more in Show Log so the next report shows where time goes.

## Fixed

- Scrolling the Waveform and Spectrum no longer treats every step as new audio. Before, each scroll step cleared the Spectrum strips and drew the Waveform again, which caused the stutter reported in #426.
- The Waveform redraws on whole device pixels, so the picture stays steady at 110% and 125% display scale.
- Multitrack: the playhead line and its ruler marker are moving elements. Playback no longer redraws every lane and the ruler on each frame.
- Multitrack lanes draw on whole pixel columns, so a lane does not shimmer while it scrolls and a tiny scroll does not redraw it.
- The overview strip no longer redraws on every playhead step or view change.
- Follow Smooth in Multitrack: the Follow Playhead button cycles Off, Follow, Follow Smooth.
- The Editor tab title follows the file shown in the Waveform editor (#456).

## Added

- Help > Altered Audio Editor Discord, and a Discord button next to the Workspace switch.
- Help > Show Log lists draw times for the lanes, the ruler, the overview strip and the Spectrum colors, next to the Waveform and Spectrum pictures.

## Inside

- A new Rust drawing crate (`os-draw`) with the Waveform column math. The app does not use it yet.
