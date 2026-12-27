# Altered Audio Editor 0.75.27

The rest of the panels compared, and far less written to your drive.

## The Rust interface

- **Long files stay in memory when there is room.** Every file over two minutes used to be decoded into a temporary file, about 1.4 GB for an hour. That now happens only when memory is short: the editor uses up to a quarter of what is installed and always leaves some free. Copies left behind by a crash are deleted at the next start.
- **Video pictures can be drawn by the graphics card.** New, and off until you turn it on: Video panel > Draw pictures with the graphics card. It takes that work off the processor and keeps the picture sharp while it plays. Please say how it goes, with the playback log on.
- **Edit Notes** has the normal view's layout: two rows of tools, the hint line, Cancel and Done, and a scroll bar for the keys. Drag with the middle button to move around.
- **Markers, Review, Takes, QuickPass and Batch Convert** line up with the normal view, and so does Batch Convert's Output Settings.
- **Removing a file that is on the timeline asks first.** Remove it with its clips, in one undo step, or keep it.
- **Panel tabs move along** so the one you picked is always in view.
- The number of selected clips shows above the overview.

The Rust interface is off by default (Edit > Settings > General > Experimental). Use a copy of your session.
