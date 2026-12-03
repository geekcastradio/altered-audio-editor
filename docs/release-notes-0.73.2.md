# Altered Audio Editor 0.73.2

Fixes for Dean's report on #359, a typed clock, and a simpler close question. There was no published 0.73.1. No new keyboard shortcuts.

## New

- **Type a time into the clock.** Click the position clock, type a time such as 1:15.5 or 0:01:15:12, and press Enter to move the playhead. Escape leaves it as it was. Right-click the clock to change its format.
- **Follow Smooth.** In the Waveform editor the Follow button now cycles Follow, Follow Smooth and off. In Follow Smooth the view holds until the playhead reaches the middle, then scrolls with it.
- **Snapping strength in the menu.** Edit > Snapping lists Light, Normal, Strong and Very Strong. It was only in the Snapping button's right-click menu.

## Changed

- **L, R and M** next to the clock are grouped with a speaker icon, show which one is on, and grey out when nothing applies (nothing playing, or a mono file).
- **Closing with unsaved work.** A session on its own asks Save, Don't Save or Cancel. Save All and Don't Save Any appear only when more than one audio file has unsaved edits. The question is wider and its buttons no longer spill their text.

## Fixed

- Moving a Spectrum Box no longer squashes it. It keeps its on-screen height and stops at the top and bottom of the view.
- The Spectrum no longer goes blank while the view pages during playback or while you drag the slider. It draws a wider strip and fetches again only near its edge.

## Known limitations

- Windows is the tested system. Follow Smooth, the Spectrum change and the new close question were built without a screen to try them on, so please report what you find.
- Everything listed as a known limitation in 0.73.0 still holds.
