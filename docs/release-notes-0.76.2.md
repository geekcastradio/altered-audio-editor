# Altered Audio Editor 0.76.2

Fixes for the Rust interface.

- **Sessions open with less waiting.** The program looked for the audio files on disk again and again. It now looks once, away from the window.
- **Files Not Found is now one list.** Each missing file has a line with its state and folder. Link Media links the picked one and others in the same folder. Search a Folder looks for all of them, also in the folders inside. The list stays open until you close it.
- **Nothing covers your tracks while audio is read.** Each clip shows how far its file is, and so do the Files panel and the editor's tab. The total, the time left and Cancel are in the status bar.
- **Right-click menus are dark now,** like the menus at the top.
- **The bar over a spectrum selection is one row:** Play, turn down by 12 or 24 dB, Repair, Remove and Clear. The times and frequencies show at the sides of the box. The three dots open Spectrum Controls, where you can type them and set the repair strength.
