# Altered Audio Editor 0.75.32

In both interfaces.

- **Hear yourself through your plug-ins while recording.** With Monitor Input on, the whole Voice Chain is heard, plug-ins included, and a control you move is heard at once. A plug-in that adds more than 12 ms of delay is left out of what you hear, and the program says so. The recording is not affected.
- **The Soundboard plays live.** Press a pad while the session plays or records and you hear it at once, over everything else. When you stop, the sounds are on a Soundboard track where you played them. The nine pads can be given to the buttons of a controller (Edit > Controllers).
- **Play and record a MIDI keyboard.** With View > Music Mode on, a MIDI track has an R button. Press it and play: you hear the track's instrument, and Record keeps the notes. The sustain pedal works. MIDI Input in the track's right-click menu picks one keyboard.
- **H.265, VP9 and AV1 video in the built-in decoder.** When Windows has no decoder for a video, the built-in one takes over by itself, so an H.265 video can show without Microsoft's extension. A phone video filmed upright stands up.
- **The sound of some H.265 videos would not open.** It does now.
- **Fixed in the normal interface:** an edit made right after you stopped or scrolled could move the playhead back.
- **Fixed in the Rust interface:** keys and controller buttons given to the Soundboard pads do something, and the menu says what each pad holds.

The keyboard and the pad controller have been tested without the real thing: tell us how they behave with yours.
