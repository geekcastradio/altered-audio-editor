# Altered Audio Editor 0.75.38

- **Find Music** (Multitrack menu, in the Rust interface): lists the stretches of a session that have music in them, under talk or on their own. Listen to each, then mark them, mute them or hand them to Remove Music. It listens for held notes and a steady beat, on your computer. In long conversations it can also mark a few short stretches of talk, so look through the list first.
- **Plug-in windows on Linux:** a VST3 or CLAP plug-in opens its own window there, as it does on Windows.
- **Plug-ins on a Mac:** VST3 and CLAP plug-ins load, and open their windows. Before, a Mac loaded none at all.
- **A session that does not open, or a save that fails,** is said in the middle of the window in the Rust interface. It was a small line at the bottom that went after a few seconds.
- The way in for other languages is built (`docs/languages.md`). No language is included yet, so nothing looks different.
- The built-in video decoder, caption reading and AAF export are moved to newer versions of the libraries they come from.

Plug-ins on Linux and Mac have only been tried with our own test plug-ins. If one of yours does not load or its window looks wrong, please tell us which.
