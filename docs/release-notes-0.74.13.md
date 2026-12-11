# Altered Audio Editor 0.74.13

Long files in the Spectrum, audio streams of videos, and a cache cleanup button.

## New

- The Spectrum draws a view longer than 20 minutes, so zooming all the way out shows a whole long file.
- Settings > Cache > Clear Unused Edit Results deletes Spectrum and Voice Chain results that no open or recent session uses. Untitled files and recordings are never touched.

## Fixed

- Editing a clip's part, Make Unique Copy and Edit Original keep the clip's chosen audio stream of a video, instead of switching to the default one. (#493)
- Double-clicking a stream row in the Files panel opens that stream in the Waveform editor. (#493)
- The Windows build includes ASIO again. 0.74.11 and 0.74.12 shipped without it.
