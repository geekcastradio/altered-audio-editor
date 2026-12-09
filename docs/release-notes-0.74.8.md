# Altered Audio Editor 0.74.8

Smoother video pictures, a narrow Voice Chain panel that lays out properly, and an experimental native waveform for Windows.

## Fixed

- In a narrow left column the Voice Chain Presets row was squeezed out of shape. It now wraps and the preset name shortens with an ellipsis.
- In the Waveform editor the level strip labels and the channel buttons are centered.
- Video pictures are now asked for at most 1280 pixels wide, down from 1920. Each picture is about 3.5 MB instead of 8 MB to copy and paint, which should ease the stop-and-go reported while playing a video. This is a likely fix, not a confirmed one. (#426)

## New (experimental, off by default)

- Settings > General > Experimental > Native waveform (Windows). The Waveform editor lanes are drawn on the graphics card for smoother scrolling and zoom. It covers plain files only; anything else, and every other system, keeps the usual drawing. Menus and dialogs hide it while they are open.

## Inside

- The startup timing (in Help > Copy Bug Report Details and `startup-timing.log`) now records more steps around the window restore (restore started, planned, resized, layout released, window shown). This is to find the 1 to 2 second layout flash and the gap before the first picture on Linux. (#426)
- Files with more than one audio stream: the core can list the streams, probe them, and read peaks, levels and playback from a chosen one. Nothing in the interface uses it yet. (#493)
