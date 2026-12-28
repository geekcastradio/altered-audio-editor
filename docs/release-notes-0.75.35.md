# Altered Audio Editor 0.75.35

**New**

- **The Rust interface is in every download now.** The Linux and Mac builds and the MSI did not have it. The switch is in Edit > Settings > General. It has not been tried by hand on a Mac or on Linux yet, so please tell us how it goes.
- **Open With from Finder** works in the Rust interface on a Mac: a double click, Open With, or a drop on the Dock icon.

**Fixed**

- **HE-AAC files in the Rust interface** open at their full rate. They were read at half of it, with the top of the sound missing. The normal view was right.

**Under the hood**

- The Rust interface has its own updater. It reads the same file from the same place and checks the same signature, and it also refuses an old version offered as a new one. The normal view keeps the updater it had.
- The music remover and the assistant companion now show their name, version and maker in Windows.
