# Altered Audio Editor 0.76.3

Video, and a workspace for repairing sound. All of it is in the Rust interface.

- **A video's sound is there at once** (issue 493). It shows in the Files panel and as a clip on a track right away, with how far it is read, and the waveform fills in behind it. Before, nothing showed until the whole sound was read, and the file was never listed. A video's other audio tracks are listed too.
- **A video opened in a session that has audio brings its sound along,** on a track with nothing on it. Undo takes it off.
- **The video has a window of its own.** Press the picture, or Own Window under it, and size it or move it to another screen. Full Screen fills the screen. In that window Space plays, F or a double click fills the screen, and Escape goes back.
- **Sharper pictures with hardware decoding.** Windows could stretch a picture a little while it was decoded, which made it soft and showed the wrong size. It is now asked for the picture as it is.
- **A tidier Video panel.** The picture has more room. The file and the decoder choices are under Details.
- **Workspace: Video Edit** now has the video large over the timeline. If you had moved panels in it, it stays as you left it: Window > Workspace > Reset Workspace shows the new one.
- **Workspace: Clean Up** is new, for repairing sound. Analysis, Phase Wheel and Spectrum Controls sit over the editor, with QuickPass and History on the left.
- **Analysis is a panel too** (Window > Analysis): frequency, statistics, histogram and problems, beside your edit instead of in a box over it.
