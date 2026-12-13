# Hand test: the Video Reference bar and 0 Hz drivers

1. Open a video. Click and drag along the Video Reference bar under the ruler. The playhead follows. The picture's start (Video starts at in the Video panel) does not change.
2. Drag the small grip at the bar's left end. The picture moves and Video starts at changes. Undo puts it back.
3. Scroll so the left end of the bar is off screen: the grip is gone. Type a value in Video starts at to move the picture.
4. (ASIO driver reporting 0 Hz, such as one with no interface behind it) Play. It should play at a listed rate, or give a different message, not "sample rate must be at least 1 Hz".
