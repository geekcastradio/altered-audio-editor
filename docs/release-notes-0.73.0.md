# Altered Audio Editor 0.73.0

New ways to see and shape overlapping clips, a frequency mask for clip effects, and a batch of smaller fixes. No new keyboard shortcuts.

## New

- **Unfold Layers.** When clips on a track overlap, an LY key appears in the track header. Click it to show each layer in a band of its own, so a buried clip is easy to reach. Drag a clip down a band to bring it forward, or up to send it back. It changes only how the track is shown and is not saved.
- **Mask a clip to a frequency range.** Clip > Mask to Frequency Range makes a clip's Voice Chain act only inside a box of time and frequency, for example a hum below 180 Hz in one stretch. The rest of the clip plays untouched and your file never changes. Clip > Remove Mask undoes it. The clip plays from a copy kept in the cache folder, so a long clip waits a moment after you change the box or the chain.
- **Record-over silence.** When a punch-in replaces audio, the old audio on the armed tracks goes quiet from the punch point until you stop recording. The pre-roll still plays it.
- **Preview Voice Chain on a selection.** In the Spectrum view, hear the chain on just the selected area with two seconds of untouched sound either side.
- **Dropout count.** The status bar shows Dropouts: N when playback breaks up. Hover it for common causes.
- **Timecode Rate.** View > Timecode Rate sets 24, 25, 30, 50 or 60 frames for the timecode display.
- **New presets** for Echo, Chorus, Flanger, Phaser, Distortion and Multiband.
- **Effect search** in the Voice Chain slot menus also matches an effect's family, so typing "dynamics" finds Limiter too.
- **User Guide** sections on overlapping clips and clip masks.

## Changed

- **Remove Music** uses about half the memory at its peak, and Remove Music from Files no longer makes a copy of a plain WAV first.

## Known limitations

- Windows is the tested system. Clip masks have only been tested with a tone, not on real speech. Record-over silence and Unfold Layers were built without a screen or speakers to try them on, so please report what you find.
- Unfold Layers is not remembered between runs.
- Masks need a mono or stereo clip that is not reversed, looped or stretched.
- Everything listed as a known limitation in 0.72.0 still holds.
