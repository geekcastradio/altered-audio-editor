# Altered Audio Editor 0.74.12

Opening a video puts its sound on a track, and the ASIO build is fixed.

## Fixed

- Opening a video now adds its sound to a track even when the system's video reader reports no sound for the file.
- A video with no sound shows a notice and the tracks, not the "Nothing open" screen.
- The Windows build includes ASIO again. 0.74.11 shipped without it because the SDK build step failed.
