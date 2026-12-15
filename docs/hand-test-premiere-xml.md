# Hand test: Premiere XML (Final Cut Pro 7 XML) both ways

Needs Premiere Pro or DaVinci Resolve (either one is enough).

1. Make a session with two or three audio tracks, a stereo file and a mono file, and a few markers. File > Export > Edit Lists, pick Final Cut Pro 7 XML, frame rate to match your project, Export.
2. In Premiere: File > Import, pick the .xml. A sequence appears with the clips in the right places. A stereo file sits on a left and a right track. If Premiere asks for media, point it at the same files. Markers show on the sequence.
3. In Resolve: File > Import > Timeline > Import AAF, EDL, XML and pick the .xml.
4. In Premiere, edit a little (move a clip, trim one), then File > Export > Final Cut Pro XML.
5. In Altered Audio Editor: File > Import > Session, pick that .xml. Expect the same tracks and clips, the stereo pair back as one stereo track, and a notice saying what was left out (effects, volume).
6. Tell us what Premiere or Resolve said at each step, including any warnings or media prompts. This was checked against FilmCraft's reader only, not against Premiere or Resolve.

## Clip gain and fades

Make a clip with a fade in, a fade out and a clip gain of about -3 dB. Export Final Cut Pro 7 XML and open it in Premiere or Resolve: the clip should show an Audio Levels change that ramps up at the start, holds at the gain, and ramps down at the end. If the ramps sit in the wrong place on a clip that starts partway into its file, tell us: the keyframe times are written against the file, not against the clip, and Premiere may expect the other. Do the same with the .fcpxml file in Final Cut Pro.
