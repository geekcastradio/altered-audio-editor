# Hand test: MIDI file import and export

1. Open a session with a MIDI track that has a few notes. File > Export > MIDI File, save it, and open it in another MIDI program or player. The notes, tempo and time signature match.
2. File > Export > MIDI File with no MIDI notes in the session: the item is greyed out with the reason.
3. Open a new session. File > Import > MIDI File and pick the file from step 1. A new MIDI track appears with one clip, and the notes sit where they were. Undo removes the track and the clip in one step.
4. Import a MIDI file with several tracks: each becomes its own track. A file with one track that uses two channels becomes two tracks.
5. Import a file whose tempo differs from the session: the notice names the file's tempo and the session keeps its own.
6. Try a file that is not MIDI (rename a text file to `.mid`): a plain message, nothing added.
7. Muted clips and notes past the end of a clip are not in an exported file.
