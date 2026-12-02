# Altered Audio Editor 0.71.1

A small fix release after 0.71.0. It fixes two things found while testing 0.71.0. No new keyboard shortcuts.

## Fixed

- **Startup flicker.** The app used to open in a small window, hesitate, then jump to the full window. It now stays hidden until the window is in place, then appears once. If the interface ever fails to start, the window still shows after 5 seconds.
- **Laggy video.** Playback used to find a fresh key frame for every picture, which cost seconds per picture on files with few key frames. It now reads forward from the last picture and only seeks when you jump or step back. Hardware decoding was never the cause, so that setting makes no difference to this.

## Known limitations

- Windows only for now, as in 0.71.0.
- Both fixes have not been checked on a real PC yet. After updating, open the same video and look at the "ms per picture" line in the Video panel. Please report that number with the "slowest" figure.
- Everything listed as a known limitation in 0.71.0 still holds.
