# Altered Audio Editor 0.74.11

The Video panel now plays through the system video player.

## New

- The Video panel uses the web view's own video player, which decodes on the graphics card and keeps its own timing. This is the main fix for stuttering video. (#426)
- Settings > Video > Video player: System or Frames. Frames is the old decoder, kept as a fallback.
- Video sharpness now starts at Full.
- The video picture follows the playhead in the Waveform editor, not only in Multitrack.

## Fixed

- MP4 files made by ffmpeg now show their audio track titles in the stream list. (#493)
- The transport bar wraps instead of scrunching in narrow windows.
- The picture fills the Video panel.
- The Video details line splits decode, seek and scale cost.
