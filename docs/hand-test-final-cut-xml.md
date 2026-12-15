# Hand test: Final Cut Pro export

Needs Final Cut Pro.

1. Make a session with two or three audio tracks, a stereo file and a mono file, and a few markers. File > Export > Edit Lists, pick Final Cut Pro (.fcpxml), frame rate to match your project, Export.
2. In Final Cut Pro: File > Import > XML, pick the file. A project appears with the clips in the right places, each track on its own lane, and the markers on the timeline.
3. If Final Cut asks for media, point it at the same files.
4. Tell us what it said at each step, including any warnings. This was checked against FilmCraft's reader only, not against Final Cut. Then in the editor: File > Import Session, pick a .fcpxml exported from Final Cut. Expect the same clips and lanes back as tracks, and a notice about anything left out.
