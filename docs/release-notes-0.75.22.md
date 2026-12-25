# Altered Audio Editor 0.75.22

## About the download size

The app carries two interfaces for now: the normal one, and the new one written in Rust that we are testing. That makes the Windows installer about 7 MB larger than it was in 0.75.16, and it may grow a little more. Once the Rust interface does everything the normal one does and has been tested, the old one comes out and the size goes back down.

You do not need to do anything. The Rust interface is off unless you turn it on in Settings.

## New

- Open `.ptx` sessions: audio tracks, clips, fades, clip gain, volume and pan automation, buses, sends and markers. Plug-ins and MIDI are left out, and the notice says so.
- Dropping a `.fcpxml` or `.dawproject` file on the window opens it.

## Fixed

- Saving an MP3, FLAC or WAV in the Waveform editor keeps its title, artist and other tags, its cover art, and a WAV's broadcast information. Save and Save Audio As both lost them before.
- Tracks opened from `.rpp`, `.aup3`, `.aup4` and `.dawproject` files keep their pan. They came in centered.
- An input that is unplugged or stops while you record is said at once. What was recorded stays. Plug it back in and the take goes on, with silence for the part that was missed.
- A track that gets no sound is named five seconds into the take, not after it.

## New, experimental Rust interface

- The Voice Chain panel is rebuilt: a power button on every effect and one for the whole chain, sixteen numbered slots you can drag between, presets by group with favorites, and preset files in and out. An effect dragged onto a track's header goes to that track as a copy.
- QuickPass in full: clicks, clipping, silence, short noises and sound; Repair, Strip, Turn Down, Split and Mark; your saved presets; and the open file in the Waveform editor.
- Batch Convert in full: saved chains, editable steps, zips and dropped files, naming patterns, tags and Output Settings.
- The Markers, History and Time Info panels and the status bar do what the normal ones do.
- Save writes over an open WAV, FLAC or MP3 in its own format, after asking.
- Cover art in the Metadata panel.
- The Drive Manager list shows dates and works from the keyboard. The Video tab fits its picture to the panel, with the start time as a number to type.
- Settings for copying audio into the session's folder.
- Normalize shows the levels, the change and the new peak before you apply it, and can raise each side by itself.
- Insert Silence can silence the time selection without moving anything.
- Sync Tracks lets you pick both tracks, and shows how strong the match is before it moves one.
- Generate, Session Properties, Close Dead Space, Add Ad Slot, Amplify and Stretch check what you type as you type it. Export Markers and Chapters works on an open file too.
- Unsaved work is offered back after a crash.
- The window opens where you left it, and its title names the session. Double-clicking a file opens it in the window that is already open.
- The cache is tidied after the start and kept under your limit.
- Each open session has a tab in the Editor's title row.
- Rest the pointer on a button to see what it does and its shortcut. A greyed menu command tells you why and what to do first.
- Moving a fader with the mouse wheel records into an automation take.
- The welcome pages, the Phase Wheel's colors, and picking what to copy from the Network Library.
- Closing with several edited files offers Save All and Don't Save Any. Saving an edited file on the way out writes it where it is, then goes on closing.
- Files dragged from outside, a library or the Drive Manager show where they will land, and land together as one step. Several at once go on the tracks below that have room.
- The Voice Chain's meters move for the open file too, the Phase Wheel's dots leave a trail, and QuickPass keeps the right tracks left out when you move tracks.
- A long session with thousands of cuts takes far fewer drawing steps, so scrolling and zooming should be lighter on the computer.
- Settings > Cache can store recordings as FLAC when you save, and New Session can delete a template.

## Fixed, experimental Rust interface

- Choosing a preset of one effect adds it to the Voice Chain. It replaced the whole chain.
- A Voice Chain that was switched off in a session stays off, and effects keep their numbered slots.
- Lists longer than the window scroll with the wheel. Their last rows could not be reached.
- A session can be saved on a computer with no sound output.
- Cancelling Apply Voice Chain on a long file leaves the chain in place. It was cleared.
- Audio FX and Sound Types no longer reset the plug-ins that share the Voice Chain with them.

The Rust interface is off by default. Use a copy of your session.
