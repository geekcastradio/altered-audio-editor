# Altered Audio Editor 0.75.23

## The Rust interface, side by side with the normal one

- We ran both interfaces next to each other in the real program and fixed what was different: how the program opens, the recording controls, play and stop, track headers, dialogs, menus, keys and how text looks.
- Space ends a recording, and pausing keeps your place. The zoom and arrow keys no longer do everything twice.
- Double-click a track name or a number beside a knob to type in it. Splitting cuts the clips under the playhead, and undo keeps what you had selected.
- The menus work from the keyboard: Alt and the underlined letter, the arrows, or the first letter of a row. Type in the Effects menu to search it.
- A quick drag starts where you pressed.
- About thirty dialogs and most panels were compared one by one and now match. Loudness Match, Normalize, Generate and the Files columns remember what you chose, in both interfaces.

## Fixed

- Frame Decoder: the video was sent back to an earlier picture about once a second while it played. We found one more cause and fixed it. Please tell us how it plays on your computer.
- Sound of videos in MKV files: after a jump it could be up to five seconds off. It now lands where you jumped.
- Waveform editor: the drawing of what a Voice Chain does lines up with the waveform at the end of a file.
- The video playback log now starts with your system, processor, memory and graphics card, so a problem is easier to trace. The file stays on your computer unless you send it.

## New, in both interfaces

- **Pre-render Track.** The lightning button under the Voice Chain, or a track's right-click menu. The track plays from a file, so heavy effects stop loading your processor. Your clips and effects stay as they are. Change anything and the effects play again until a new file is made. The file is made while nothing plays or records, and exports always use the real effects.
- **Automate the whole Voice Chain.** Input Gain, Output Gain, Mix and Power can move over time. On a clip, use the small menu in its title bar. On a track or bus, pick them in an automation lane. Power switches the whole chain on and off without a click.
- **Effects after the fader.** The button beside Pre-render puts a track's or bus's effects after its fader and pan. Handy for a limiter or a compressor that should react to your fader moves. `.sesx` sessions keep the setting.
- **CLAP plug-ins.** Scan finds them beside your VST3 ones, and they work the same way: in Voice Chains, with their own window on Windows, their settings saved in the session, and automation. CLAP instruments play MIDI tracks. Like VST3, each runs in a process of its own, so a crash does not take your session down. Tested with our own test plug-ins so far, so tell us how yours do.
- The Editor's right-click menu can load and save Visibility Presets and open Clip Properties. Both were built, but the menu showed them greyed.

## Changed

- VST2, 5.1 tracks and two panel commands are gone from the menus. They were always greyed and are not coming. VST3 works as before.
- The privacy page and the README say it plainly: the program never uses your audio to train AI.

The Rust interface is off by default (Edit > Settings > General > Experimental). Use a copy of your session.
