# Altered Audio Editor 0.74.0

A second Remove Music engine, Remove Music on every system, Normalize to peak, RMS or loudness, and a calmer playhead. No new keyboard shortcuts.

## New

- **MDX-Net engine for Remove Music.** Choose the engine in Clip > Remove Music or in Settings > Music Remover: Demucs, or MDX-Net. MDX-Net is built in (the model is in the installer and the portable zip), runs in pure Rust with no outside runtime, and works at any sample rate. Nothing is sent anywhere.
- **Remove Music on Linux and macOS.** The Linux AppImage and deb and both Mac builds now carry the separator and the built-in model, like the Windows one. These builds are still experimental. If a part fails to build, that build ships without it and says so.
- **Normalize to peak, RMS or loudness (#443).** Effects > Amplitude > Normalize shows the Peak, RMS and Loudness of the left side, the right side and both, and normalizes to the target you pick. "Each side on its own" levels the two sides separately.
- **Show Average Level (RMS) (#443).** View > Show Average Level (RMS) draws the average level over the waveform in the Waveform editor.
- **The Voice Chain shows in the waveform (#443).** With a Voice Chain on in the Waveform editor, the waveform is drawn as the chain will make it sound, over the original. It follows chain changes as you make them. It previews up to five minutes of view at a time.

## Changed

- **Added audio stays where it is by default.** The "Copy into the session folder?" question is off. Settings > Session Media has three choices: Ask me each time, Leave them where they are (the default), and Copy them into the session folder.

## Fixed

- **Playback no longer redraws the Waveform, ruler and Spectrum each frame (#426).** The playhead is now a small moving element, so playback does not repaint the spectrogram, the pitch line and the scales just to move a line. See the limitation below.
- **Batch Convert (#437, #438, #439).** Shift-click selects a range and Ctrl+A selects all in the Batch list, newly saved Voice Chain presets show up in Batch Convert, and loudness match across many clips settles in one run.
- **Insert several files the way you choose (#434).** Files > Insert into Multitrack has three plain choices: One After Another on the Selected Track, Each on Its Own Track From the Playhead, and As New Tracks.
- **Stopping a recording no longer freezes the window.** The take is finished off the window's own thread.
- **Follow Smooth at a deep zoom,** and the opening seconds of a file now draw ready in the Waveform and Spectrum, so the first scrub does not wait.

## Known limitations

- The playhead change for #426 was built without a way to watch it on a real screen. Please say whether the flicker and lag are better, how long the file was, and whether the Spectrum was shown. #426 stays open until that is confirmed.
- The Voice Chain preview in the waveform may lag on very long files or heavy chains. The old picture stays until the new one is ready.
- Remove Music on Linux and macOS has not been tried on real machines. If Clip > Remove Music says there is no separator program, say which system and which package you used.
- The MDX-Net model is built for speech and music mixes. A clip with a lot of energy near 8 kHz (a thin phone-like voice) is a hard case.
