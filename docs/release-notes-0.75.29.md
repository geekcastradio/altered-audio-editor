# Altered Audio Editor 0.75.29

## Both interfaces

- **Jumping into an MP3 or OGG lands exactly where you asked.** It was about 25 milliseconds off, which could put one host slightly out of time with another after a jump.
- **A damaged spot in a file no longer moves the rest of it.**
- **The cache is limited to 5 GB by default.** Files the program can rebuild go first, and recordings and untitled files are never deleted for you. If you had it on "No limit", pick that once more in Settings > Cache and Files.

## The Rust interface

- **Long MP3, FLAC, OGG and Opus files take far less memory.** An hour of MP3 took 932 MB in our test and takes 286 MB now, with nothing written to the drive. Most of them open faster too.
- **Video uses the graphics card by default.** The Video panel says what the card does and has the switches. If the card cannot do it, a plainer way takes over at the same place in the video.

The Rust interface is off by default (Edit > Settings > General > Experimental). Use a copy of your session.
