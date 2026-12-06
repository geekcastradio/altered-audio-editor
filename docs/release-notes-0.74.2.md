# Altered Audio Editor 0.74.2

A steadier waveform. No new keyboard shortcuts.

## Fixed

- **The waveform outline no longer shifts while playing or scrolling (#426).** Each time the waveform picture was drawn again, its pixel columns cut the audio at different places, so the outline changed and gaps appeared and vanished. Columns now sit on one fixed grid over the whole file, so a stretch of audio always draws the same way, however often the picture is redrawn.

## Known limitations

- This was built without a way to watch it on a real screen. #426 stays open until reporters confirm. If it still flickers, please say the file length, the zoom level, the Windows display scale (100%, 125%, 150%) and what Help > Show Log shows after 30 seconds of playback.
