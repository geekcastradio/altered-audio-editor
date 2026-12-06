# Altered Audio Editor 0.74.1

Smoother video and playback, and a way to see where the time goes. No new keyboard shortcuts.

## Fixed

- **Video follows playback more closely (#426).** While a clip plays, the video decoder now reads the next picture ahead of the request, so each frame is ready sooner. In a test with a 1080p 25 fps file, the wait per picture dropped from about 49 ms to about 21 ms at 1920 wide, and from 28 ms to under 4 ms at 640 wide.
- **The decoder keeps about a second of pictures ready.** While a clip plays, the video decoder works ahead and keeps the next frames already scaled to the panel's size, so each request is a lookup. Scrubbing back or changing the panel size starts the line again.
- **The Spectrum keeps the strips beside the view ready.** When zoomed in, the strips to each side of the view are made while you look, so scrolling, dragging the slider and playback swap in a picture that is already drawn.
- **The Waveform does less on a scroll.** With no selection, markers or recording in view, scrolling only slides the picture.
- **Pictures shrink faster.** Scaling a video frame down is now much quicker and gives exactly the same pixels as before.
- **Waveform and Spectrum redraw with less work.** Theme colors are read once and kept for a moment, not looked up again on every redraw.
- **The "canvas with a width or height of 0" error is gone.** A drawing step is skipped when the finished picture has no size.

## New

- **Help > Show Log.** Shows the timing of video pictures and waveform and Spectrum redraws, slow moments during playback, and recent errors. Copy puts it all on the clipboard so it can go into a report. Nothing is sent anywhere.

## Known limitations

- The Windows video path (Media Foundation) could not be timed in the build workspace. #426 stays open until reporters confirm. If lag remains, play a 25 fps video in Multitrack for 30 seconds, then open Help > Show Log, press Copy and paste it into the issue.
