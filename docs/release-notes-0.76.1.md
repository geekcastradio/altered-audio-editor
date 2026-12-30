# Altered Audio Editor 0.76.1

Fixes for the Rust interface.

- **Videos show sooner.** The waveform and the sound are read at the same time, and the file opens as soon as its main sound track is ready. A video's other sound tracks appear in the Files panel after it, one by one.
- **The two checkboxes in the Video panel work right away** when a video is open in the Waveform editor: hardware decoding, and drawing with the graphics card. Before, they waited until the video was opened again.
