# Altered Audio Editor 0.70.8

A small release after 0.70.7. It adds Remove Music for taking music out from under speech, which is what old episodes need, a seek bar for Files panel previews, and a clearer Video panel. No new keyboard shortcuts.

## New

- **Clip > Remove Music.** Splits the selected clips into voice and music on your computer's graphics card and keeps the part you choose. Nothing is sent anywhere. Each clip is copied first, so your original files are not changed, and one undo puts every clip back. The new audio is kept in a "Music Removed" folder next to the session.
- **You add the model file yourself.** The model (Meta's Demucs, about 84 MB) is not part of the editor and the editor does not download it. The dialog opens the download page in your browser, and you pick the file you saved. The licence of the trained model is not clear: its author says it is provided for scientific purposes and is not covered by the MIT licence the code has, so check that your use of it is allowed before you rely on it.
- **A seek bar in the Files panel preview.** Drag it to hear a file from any spot before you put it on a track. It works while playing or stopped.
- **The Video panel says why it is black.** The "Start at" box is now "Video starts at (s)" and explains itself: it places the video on the session's timeline and does not move the playhead. When the playhead is before the video's start, or past its end, the panel says so instead of showing a black picture with no explanation. This answers the question on issue 321.

## Known limitations

- Windows only for now. The separator program is not in the Linux and macOS builds.
- First version, tested only with its own pieces; the separation itself runs for the first time on your computer. Try a short clip first. The first run is slower while the graphics card prepares.
- A clip is read whole into memory, so a very long one uses a lot. Singing counts as voice, and some voice can end up in the music part or the other way round.
- Everything listed as a known limitation in 0.70.7 still holds.
