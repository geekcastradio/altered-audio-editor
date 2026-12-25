# Altered Audio Editor 0.75.20

## Fixed, normal view

- Applying effects with a heavy VST3 plug-in in the Voice Chain no longer waits for the picture of its result over the waveform. Chains with a plug-in are not drawn over the waveform.

## New, normal view

- View > Hide Voice Chain in Waveform turns that picture off for every chain.

## Fixed, experimental Rust interface

- Settings fits its box and scrolls, and every dialog sits in the middle of the window at any size. In 0.75.18 and 0.75.19 the page ran off the bottom and the switch to leave could be out of reach.
- "Back to the Normal View" is always at the bottom right. It turns the Rust interface off and opens the normal one.
- Recording uses the normal view's recorder, records every armed track and keeps the take on disk as it goes. Do not record in the Rust interface of an older version.
- Sound plays through the output you chose in both editors.
- Buttons that did nothing now work: + Mono, + Stereo and + Bus, the level box over the waveform, the Files search, and Follow, Spectrum, Save and Close over the waveform. The Files list scrolls.

## New, experimental Rust interface

- The spectrum in the Waveform editor: picture, pitch line, box, lasso, brush and spot repair, reduce, remove, repair and play an area, and the Spectrum Controls panel.
- VST3 plug-ins: the Plug-in Manager, a searchable effect list, plug-ins' own windows, and their settings saved with the session.
- Live meters everywhere, a full Mixer, a transport bar under both editors, and the Drive Manager.
- Editing one side of a stereo file, markers in the Waveform editor, and pasting from one file into another.
- The rulers show marks finer than half a second.

The Rust interface is off by default and not finished: MIDI, automation recording and some panels are still missing. Use a copy of your session.
