# Altered Audio Editor 0.75.3

## New

- The ad read length is checked when you export a mix. If an ad slot marker has a contracted length and the read is more than 5 seconds off, the export notice says so.
- The guide has a new section on fixing the sound of a clip from a video editor: export the audio, open it here, repair it, and Save replaces the file.

## Fixed

- Video no longer stops with "seek error: requested seek timestamp is out-of-range" when the playhead is past the end of the video. The built-in decoder steps back and tries again.

## Changed

- The native waveform setting is hidden for now. Everyone gets the usual drawing. It may come back once it is reworked.

## Known

- With the frame decoder, the picture can fall behind on video it cannot decode in real time. The system player is the default and is not affected by this.
- The system player can still drift on some MKV files. Not found yet.
- ASIO is not tried on hardware yet.
