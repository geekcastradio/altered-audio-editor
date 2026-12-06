# Altered Audio Editor 0.74.4

Open Recent and file opening fixes, a Spectrum that fills in ahead of the view, a Classic theme with theme files, a tidier Settings, and a friendlier update window.

## Fixed

- Open Recent lists sessions first, then a divider, then the audio files you opened on their own.
- Opening two or more audio files (File > Open, or from the file manager) now opens the first one in the Waveform editor and puts all of them in the Files panel. Before, they only went to the Files panel.
- Large files: the Spectrum makes the strips ahead of the view first, in the direction you are moving or playing, and the strip under the view no longer waits behind a strip made in advance. This removes the half-empty Spectrum that showed for a moment on long episodes.

## Added

- Classic theme, chosen in Settings > Appearance only. It is the darker look of earlier versions and replaces the old Panel brightness option (settings that used it become Classic). Dark stays the default and Light is unchanged.
- Settings > Appearance: Export Theme and Import Theme save your colors to a small `.altheme` file and load one back.
- The update window lists each change on the left, tagged Fixed, New, Changed or Under the hood, with a small picture and the full line for the one you pick on the right.
- Help > Show Log: a note for a slow moment now lists which timed drawings ran inside it, or says none did. This helps find the 100 to 125 ms stalls that still show about every 10 seconds on some computers.

## Changed

- Settings is tidier: the Automation page (notes only) is gone, Markers and Clips are part of Multitrack, the Amp Model option is on Effects, Time Display follows Appearance, and the explanations are shorter.
- The Discord button is centered in the header and uses Discord's blue.
- The User Guide covers themes, the update window and the 0.74 changes.

## Inside

- `examples/bench_strip.rs` times reading a short stretch of a long file at different places.
