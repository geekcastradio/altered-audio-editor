# Altered Audio Editor 0.75.26

More of the same job: making the Rust interface look and work like the normal one. Every menu, right-click menu, Settings page and workspace was compared this time. It includes everything planned for 0.75.25, which was not released.

## Both interfaces

- **Loudness Match works in its panel.** Pick the target, measure, tick what to change and apply, with the session open beside it. The dialog in the Effects menu is still there.
- **Open sessions no longer get tabs** over the Multitrack editor. Click a session in the Files panel to switch. To have the tabs back, tick Settings > Multitrack > Show a tab for each open session.
- **Spectrum Controls** take less height, so all four groups fit beside each other in a wide panel.

## The Rust interface

- **The waveform is sharp when you zoom in.** It is drawn from the file's own samples, with a dot on each at the closest zoom, in the Waveform editor and in clips. It was drawn as steps before.
- **Panels have scroll bars** you can drag: Files, Libraries, Markers, History, Batch Convert, the Mixer, dialogs and the rest. Open sessions scroll with the files.
- **Lists to pick from are darker than the panel**, so they stand out as in the normal view.
- **Track headers line up**: the meter, its two clip lights, the knobs and the buttons are where the normal view has them.
- **Video pictures are made ahead of the sound** and shown when they are due, instead of each one being asked for as it is needed.

- **Audio Devices and Channel Routing in Settings work.** You can switch between the system driver and ASIO, read an ASIO driver's channel names, rates and delay, set its sample rate, open its control panel, and send both sides to one output.
- **Menus are greyed and ticked as in the normal view**, in both editors, with and without a selection.
- **Edit > Delete, Select All and Deselect All** work on the panel you clicked last: Files, Libraries, Batch Convert or the editor.
- **Right-click menus match**, including Snapping, the clock, Files and the empty start screen.
- **Markers in an open file:** Retake, Cut This, Great Bit, Subclip, CD Track and Cart Timer.
- **Panels keep their proportions** in every workspace at any window size.
- **Your workspaces are there.** Workspaces you saved in the normal view show up, and the one you were using opens. The Workspace picker at the top right now works.
- **Libraries panel.** The library's header, items, waveforms, bins and details look the same as in the normal view.
- **Small windows.** The transport bar wraps into two or three rows, so no button is missing. The volume knob over the waveform stays in the middle.
- **Effects in the track headers.** Each header shows its chain's power button, how many effects it has and all sixteen slots. Drag an effect to move it, or onto another track to copy it.
- **Effect menus** have the search box and your Favorites. Type, use the arrow keys and press Enter.

The Rust interface is off by default (Edit > Settings > General > Experimental). Use a copy of your session.
