# Altered Audio Editor 0.75.31

In both interfaces.

- **M4A, MP4 and MOV files start with their sound.** They started 21 to 48 thousandths of a second late, because the silence their encoder puts in front was played too. Sound taken from a video now lines up with its picture.
- **Older sessions sound as they always did.** When you open one that uses such files, the program offers once to move those clips to their exact start. You can undo it, or leave them.
- **AAF files open** (File > Open, File > Import Session, or drop one on the window). Tracks, clips, gain, fades, crossfades and markers come across. Audio kept inside the file is written into a folder next to it. New, and tried on few files: send us one that opens wrong.
- **Plug-ins with a side-chain input can use it.** In the effect's window, Listen to picks the track or bus that drives it, as for Dynamics. Scan your plug-ins again so the program knows which ones have one.

An older version plays M4A clips of a session saved in this one slightly late.
