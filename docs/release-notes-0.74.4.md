# Altered Audio Editor 0.74.4

Open Recent and file opening fixes, and a Spectrum that fills in ahead of the view on large files.

## Fixed

- Open Recent lists sessions first, then a divider, then the audio files you opened on their own.
- Opening two or more audio files (File > Open, or from the file manager) now opens the first one in the Waveform editor and puts all of them in the Files panel. Before, they only went to the Files panel.
- Large files: the Spectrum makes the strips ahead of the view first, in the direction you are moving or playing, and the strip under the view no longer waits behind a strip made in advance. This removes the half-empty Spectrum that showed for a moment on long episodes.

## Added

- Help > Show Log: a note for a slow moment now lists which timed drawings ran inside it, or says none did. This helps find the 100 to 125 ms stalls that still show about every 10 seconds on some computers.

## Inside

- `examples/bench_strip.rs` times reading a short stretch of a long file at different places.
