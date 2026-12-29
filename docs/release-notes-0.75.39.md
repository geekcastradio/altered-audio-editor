# Altered Audio Editor 0.75.39

This version also has everything from 0.75.38, which was not published: Find Music (Multitrack menu), plug-in windows on Linux, and VST3 and CLAP plug-ins on a Mac.

Most of what is new came from editing and exporting a full episode in the Rust interface.

**Opening sessions**

- **A session opens at once.** The tracks and clips show right away and can be played and edited while the audio files are read behind them. Before, every file was read from start to end, one after another, before anything showed. On a USB drive that took minutes.
- A box over the tracks says which file is being read, how far it is in percent and about how long it still takes, with a Cancel button. Each clip says "Reading..." until its waveform is there.
- If files are missing, a box names them and offers Link Media. Pointing at one file finds the others in the same folder.

**Closer to the normal view**

- **Mouse pointers:** the Razor's blade, the brackets on the edges of clips, and the right shapes on faders, knobs, times, text boxes, the overview and the tracks' scroll bar.
- **Open Recent** is as in the normal view: Find Recent File, Clear Recent Files (it asks first), then sessions and files with numbers. Long paths fit, and every menu now stays inside the window.
- Scroll bars, text weight, lists and places match the normal view on Windows.
- The library's Details show only after you press a file.

**Easier to use**

- **One click on empty track space picks the track.** Double-click the space between two clips to pick the gap, then Delete closes it. This is so in both interfaces.
- **Export Mixdown** is wider and easier to read. The less used choices are folded away, and while a file is written the box shows only the file, the percent and the time left.
- **QuickPass** shows a percent while it scans. Other long jobs say how much time is left.
- The box after an export has a new look, stays until you close it and shows the file in its folder. If you would rather go straight back to your tracks, turn it off in Settings > Effects.
- The questions about unsaved changes have a new look too.

**New**

- **Spanish (beta)** for the Rust interface: Settings > Appearance > Language. It was made by machine and has not been read by a Spanish speaker yet, so some words will be off. Tell us which.
- **Plug-ins can be switched off:** Settings > Effects > Use VST3 and CLAP plug-ins.
- **Mac:** plug-ins run in a small program of their own inside the app. Only that one may load code by other makers. The editor itself, which uses the microphone, may not.
- **Linux:** sessions and audio files open with the program from the file manager (Open With).
