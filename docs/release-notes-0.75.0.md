# Altered Audio Editor 0.75.0

This release started with the light review of the legal, security, readme and how-to documents (see `docs/doc-review-0.75.0.md`).

## New

- AVI, WMV and ASF files open for their sound on Windows, through the system decoder. They are not tried on many real files yet.
- Files with a wrong or missing extension open when their first bytes say they are audio or video the app can read.
- File > Open Recent has Find Recent File, Clear Recent Files, and a right-click Remove from Recent Files on each entry.

## Fixed

- Native waveform (Windows, off by default) draws the level lines and time lines like the normal drawing.
- The lane past the end of the audio is no longer dimmed, so the grid runs across the whole lane. A thin line marks the end.

## Other

- The codec inventory in `docs/codecs.md` is current.
- Not fixed yet: an MKV can show its picture 1 to 2 seconds off the sound after a seek, and its picture can play in a stop and go way. A file with key frames 10 seconds apart shows it. Trying Edit > Settings > Video > Video player > Frame decoder may help.
