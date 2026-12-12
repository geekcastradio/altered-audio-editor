# Altered Audio Editor 0.74.17

## New

- The cache is much smaller. Each audio stream of a video is copied out once, named by its title, instead of again for every use.
- The cache cleans itself when the app closes, and a short tidy-up runs 30 seconds after start. Both can be turned off in Settings > Cache.
- Edit > Clear Cache removes unused edit results and stream copies in one click. Settings > Cache also has Clear Everything Not In Use.
- Recordings and untitled files are stored as FLAC when you save, as in 0.74.16.

## Fixed

- Reversed and masked clips now play the audio stream the clip uses, not the first one.
- Opening a video from Open Recent lists it in the Files panel.
- Opening one audio stream of a video in the Waveform editor keeps the video's picture.
- A copy of a stream that ends before the clip no longer fails.
- The Discord button is gone from the top bar.

## Release builds

- ASIO is always in the installer. If the ASIO build fails, the release fails instead of shipping without it.
