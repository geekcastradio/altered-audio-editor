# Altered Audio Editor 0.73.5

One Remove Music window, a Music Remover page in Settings, and a fix for a flicker on Linux. No new keyboard shortcuts.

## Changed

- **One Remove Music window.** Clip > Remove Music is now the only menu item. The window has a switch at the top: split the selected clips in the open session, or recordings from disk. File > Remove Music from Files is gone because the window covers it. Without a session, the file choice is picked for you.
- **Models are set up in Settings.** Edit > Settings > Music Remover holds the model card (size, what it splits into, who made it, the licence in plain words) and the Open Download Page and Choose File buttons. The Remove Music window no longer carries that set-up. If no model is in place it says so and has a button that opens Settings on that page.

## Fixed

- **Flicker with Follow Smooth on Linux (#426).** The waveform, ruler and overview strip no longer rebuild their drawing surface on every redraw while the view scrolls. This was built without a Linux screen to look at, so please say whether it is gone.

## Known limitations

- Demucs is the only model. More are added to the Settings page when they are built.
- Everything listed as a known limitation in 0.73.0 still holds.
