# Hand test: Premiere XML (Final Cut Pro 7 XML) both ways

Needs Premiere Pro or DaVinci Resolve (either one is enough).

1. Make a session with two or three audio tracks, a stereo file and a mono file, and a few markers. File > Export > Edit Lists, pick Final Cut Pro 7 XML, frame rate to match your project, Export.
2. In Premiere: File > Import, pick the .xml. A sequence appears with the clips in the right places. A stereo file sits on a left and a right track. If Premiere asks for media, point it at the same files. Markers show on the sequence.
3. In Resolve: File > Import > Timeline > Import AAF, EDL, XML and pick the .xml.
4. In Premiere, edit a little (move a clip, trim one), then File > Export > Final Cut Pro XML.
5. In Altered Audio Editor: File > Import > Session, pick that .xml. Expect the same tracks and clips, the stereo pair back as one stereo track, and a notice saying what was left out (effects, volume).
6. Tell us what Premiere or Resolve said at each step, including any warnings or media prompts. This was checked against FilmCraft's reader only, not against Premiere or Resolve.
