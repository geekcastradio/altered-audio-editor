# Altered Audio Editor 0.74.7

The window no longer freezes behind a slow video picture, and a loop that could lock up the Multitrack view is closed.

## Fixed

- Playing a video and moving around could freeze the whole window for seconds, or a minute or two. The Video panel's once-a-second check waited behind the picture being decoded. It no longer waits, and closing a video no longer waits either. (#426)
- Seeking during playback in the Multitrack view could repeat the same view change until the app locked up. A view that has not changed is now left alone everywhere. (#426)
- On a display or interface size of 110%, 125% or 150%, the waveform picture is now a whole number of device pixels wide, so it is not stretched. This is a likely fix for the shimmer reported at 125%, not a confirmed one. (#426)
- A leftover `.part` file from an export that was interrupted is cleaned up the next time the app starts.

## Inside

- Security update to `serde_json`.
- Rust copies of more small rules, each checked against the TypeScript with a shared test file: interface text rules, Amp Model summary, theme files, the spectral box, mask and clip rules. The app does not use them yet.
