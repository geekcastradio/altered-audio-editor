# Altered Audio Editor 0.75.25

More of the same job: making the Rust interface look and work like the normal one, this time with a full library, small windows and saved workspaces.

## The Rust interface

- **Your workspaces are there.** Workspaces you saved in the normal view show up, and the one you were using opens. The Workspace picker at the top right now works.
- **Libraries panel.** The library's header, items, waveforms, bins and details look the same as in the normal view.
- **Small windows.** The transport bar wraps into two or three rows, so no button is missing. The volume knob over the waveform stays in the middle.
- **Effects in the track headers.** Each header shows its chain's power button, how many effects it has and all sixteen slots. Drag an effect to move it, or onto another track to copy it.
- **Effect menus** have the search box and your Favorites. Type, use the arrow keys and press Enter.
- With nothing open, clicking the empty editor does nothing.

The Rust interface is off by default (Edit > Settings > General > Experimental). Use a copy of your session.
