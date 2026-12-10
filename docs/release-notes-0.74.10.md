# Altered Audio Editor 0.74.10

A switch to turn the video picture off, smaller pictures when playback lags, and MKV track titles.

## New

- Settings > Video > Show the video picture. Turn it off and the audio keeps playing while the picture is not decoded. A stopgap for video that stutters. (#426)
- MKV and WebM files now show each audio track's title and language in the stream list, as MP4 files already did.

## Fixed

- Video pictures shrink while playback lags and sharpen again when it catches up, so large panels no longer stall. (#426)
- Dragging a stream from the Files panel keeps that stream, and track headers accept drops.
- Files panel preview plays the stream you selected.
- Releasing a drag-selection while playing moves playback to the selection start.
- Clearer message when Spectrum or Pitch is asked for more than 20 minutes.
- For MKV files Windows cannot read, the error now points at Settings > Video > built-in decoder.
