# Altered Audio Editor 0.75.28

Lighter on memory, the processor and your drive. All of it is in the Rust interface.

## The Rust interface

- **A long WAV plays from the file itself.** It is no longer copied into memory or onto the drive. In our test an hour of stereo took 1.6 GB before and about 270 MB now, and it opens at once.
- **MP3, M4A and other files that have to be decoded** take up to half the memory when both sides are the same, as in most speech.
- **Closing a file gives its memory back.** It used to stay in use until the program closed, so memory grew with every file you opened.
- **Undo takes far less memory.** Each step used to keep the whole session twice. In a session with 3000 clips a simple edit took 2.5 MB and now takes 50 KB.
- **The window is drawn less often while playing** on fast screens, and rarely while it is minimized.
- **Temporary files left by a crash** are cleared at the next start, now also those of the music remover and the analysis windows.
- **Video can be decoded on the graphics card (Windows).** Tick both boxes in the Video panel: hardware decoding, and drawing with the graphics card. The panel says what the card does. When the card cannot do it, the next plainer way takes over at the same place in the video.

The Rust interface is off by default (Edit > Settings > General > Experimental). Use a copy of your session.
