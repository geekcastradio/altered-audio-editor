# Altered Audio Editor 0.76.0

**The Rust interface is now the one that opens.** It looks and works like the one you know, and draws itself without a web page inside the program.

- **To go back:** press Back to the Normal View at the bottom right, or turn off Start with the Rust interface in Edit > Settings > General. If you turned the Rust interface off yourself in an earlier version, it stays off.
- **If it cannot open** on your computer, the normal view starts instead.
- **Save writes your session.** Until now the Rust interface saved a copy named "(native edit)" beside it. Before a session is first written over, a copy of it as it was goes into a Backups folder next to it. If that copy cannot be made, nothing is written and you are told.
- If something else changed the session file while it was open here, that version is kept in Backups too.
- File > Restore From Backup lists the copies.
- Sessions named "(native edit)" from earlier versions open and save like any other.

Please tell us about anything that is missing, slower or looks wrong next to the normal view. It leaves the program only when the people using it say the new one does the job.
