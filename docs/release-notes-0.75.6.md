# Altered Audio Editor 0.75.6

## New

- Final Cut Pro files come back in. File > Import Session opens a .fcpxml file: tracks, clip places, trims, markers and chapter markers.
- Volume and fades now travel with the video editor files. Clip gain and fades are written to the Premiere Pro, Resolve and Final Cut Pro files and read back. A fade comes back as a plain linear fade.
- A Settings menu sits next to Help, with one entry per page. Edit > Settings also lists the pages.
- A list of supported video formats is in the User Guide.
- A small loading window shows while the editor starts, so there is no blank wait. It closes once the main window is up, after at least a second.
- The About window is a little wider.

## Fixed

- Video playback with the built-in decoder no longer seeks over and over when the player asks for the same picture twice or a little early (issue 493).
- Matroska (.mkv) files whose first picture comes after time zero now open and seek without the out-of-range error (issue 493).
- With the frame decoder, the frame rate is read from the file's own type first. This was written without a way to test it here.

## Notes

- Effects, pan and speed changes are still not carried to the video editor files. For finished sound, export a mixdown or stems.
- The built-in decoder plays H.264 only. H.265, VP9 and AV1 need the system player and the codec extensions from Windows.
- 4:4:4 H.264 files show a blank picture with no message.

## Known

- The video editor files are checked against another reader only. Not yet opened in Premiere Pro, Resolve or Final Cut Pro.
- The picture can still fall behind with the frame decoder on some files. Reports with the Video panel details line help.
