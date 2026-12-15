# Altered Audio Editor 0.75.4

## New

- Premiere Pro and DaVinci Resolve hand-off. File > Export > Edit Lists has Final Cut Pro 7 XML, which both programs import. File > Import Session opens that kind of .xml, so a cut can come back. A stereo file goes on a left and a right track and comes back as one stereo track.
- Final Cut Pro export. Edit Lists also writes a .fcpxml file with one lane per track and your markers.
- Chapters can carry a picture. Each chapter can have a picture link, and it is saved in MP3 files and read back. AAC files now carry chapters too.
- ASIO driver details. Settings > Audio Devices can read a driver's real channel names, its sample rates, buffer and latency, switch the sample rate, and open the driver's own control panel. Real channel names show in the input menus.

## Notes

- The video editor files carry clip places, trims and markers. Fades, volume, effects and speed changes are not carried, and positions are rounded to whole frames. For finished sound, export a mixdown or stems.
- A switch for native ASIO streams is shown greyed out. It is planned as an off-by-default test.

## Known

- The video editor files are checked against another reader only. Not yet opened in Premiere Pro, Resolve or Final Cut Pro.
- The ASIO driver details need an interface to test. Not tried on hardware yet.
- With the frame decoder, the picture can fall behind on video it cannot decode in real time. The system player is not affected.
- The system player can still drift on some MKV files (issue 493).
